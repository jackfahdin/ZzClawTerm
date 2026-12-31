//! Read-only conversion of an authenticated .zz file for the import wizard.
//! Whole-profile restore and selective import share the snapshot decoder.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::de::DeserializeOwned;
use thiserror::Error;
use zzclawterm_core::session_import::BackupRecords;
use zzclawterm_core::{
    CredentialCrypto, Group, OtpEntry, PortableSnapshotError, PortableSnapshotKind,
    PreparedSessionConnection, PreparedSessionImport, RawPortableSnapshot, SavedCredential,
    SavedPassword, SecretString, SessionsConfig, SshKey,
};

use super::portable::{
    normalize_backup_agent_settings, read_snapshot_entity, validate_and_migrate_agent_settings,
};
use super::{PreparedPortableImport, StorageError, decrypt_optional_secret};

#[derive(Debug, Error)]
pub enum BackupImportError {
    #[error("Incorrect backup password or damaged file")]
    PasswordRejected,
    #[error("Invalid or unsupported ZzClawTerm backup")]
    InvalidBackup,
    #[error("A backup record refers to a missing credential or connection")]
    MissingReference,
    #[error("Could not read ZzClawTerm backup")]
    Read,
}

pub fn prepare_backup_import(
    path: &Path,
    password: SecretString,
    cancelled: impl Fn() -> bool,
) -> Result<PreparedSessionImport, BackupImportError> {
    if password.trim().is_empty() {
        return Err(BackupImportError::PasswordRejected);
    }
    let file = PreparedPortableImport::read(path.to_owned(), password, &cancelled).map_err(
        |err| match err {
            StorageError::PortableSnapshot(PortableSnapshotError::Decrypt { .. }) => {
                BackupImportError::PasswordRejected
            }
            StorageError::PortableSnapshot(_) => BackupImportError::InvalidBackup,
            _ => BackupImportError::Read,
        },
    )?;
    if cancelled() {
        return Err(BackupImportError::Read);
    }
    let (snapshot, password) = file.into_records();
    if snapshot.meta.snapshot_kind != PortableSnapshotKind::Backup {
        return Err(BackupImportError::InvalidBackup);
    }
    let prepared =
        read_records(&snapshot, password).map_err(|_| BackupImportError::InvalidBackup)?;
    validate_references(&prepared)?;
    Ok(prepared)
}

fn read_records(
    snapshot: &RawPortableSnapshot,
    password: SecretString,
) -> Result<PreparedSessionImport, StorageError> {
    let mut sessions: SessionsConfig = read_snapshot_entity(snapshot, "sessions")?;
    validate_and_migrate_agent_settings(&mut sessions)?;
    normalize_backup_agent_settings(&mut sessions);
    let paths = group_paths(&sessions.groups)?;
    let token: Option<String> = read_snapshot_entity(snapshot, "master_key_token")?;
    let token = token.as_deref().filter(|value| !value.trim().is_empty());
    let mut crypto = CredentialCrypto::new(None, Some(password.clone()));
    if let Some(token) = token {
        // The envelope trims its password. Some writers wrapped the vault
        // with the exact input, so try that before the normalized form.
        if let Err(error) = crypto.encrypt_secret(token, "") {
            if password.trim() == password.expose_secret() {
                return Err(error.into());
            }
            crypto = CredentialCrypto::new(None, Some(password.trim().into()));
            crypto.encrypt_secret(token, "")?;
        }
    }
    let decrypt = |field: &mut Option<SecretString>| -> Result<(), StorageError> {
        // Early snapshots without a vault stored plaintext inside the envelope.
        // A present vault must authenticate every protected field.
        if token.is_some() {
            *field = decrypt_optional_secret(&crypto, token, field)?;
        }
        Ok(())
    };
    let mut passwords: Vec<SavedPassword> = wrapped(snapshot, "passwords", "passwords")?;
    for account in &mut passwords {
        decrypt(&mut account.password)?;
        account.has_password = false;
    }
    let mut ssh_keys: Vec<SshKey> = wrapped(snapshot, "keys", "keys")?;
    for key in &mut ssh_keys {
        decrypt(&mut key.key)?;
        decrypt(&mut key.cert)?;
        decrypt(&mut key.passphrase)?;
        key.has_key_data = false;
        key.has_cert_data = false;
        key.key_file_path = None;
        key.cert_file_path = None;
    }
    let mut credentials: Vec<SavedCredential> = wrapped(snapshot, "credentials", "credentials")?;
    for entry in &mut credentials {
        decrypt(&mut entry.password)?;
        entry.has_password = false;
    }
    let mut otp_entries: Vec<OtpEntry> = if snapshot.entities.contains_key("otp") {
        wrapped(snapshot, "otp", "entries")?
    } else {
        Vec::new()
    };
    for entry in &mut otp_entries {
        decrypt(&mut entry.secret)?;
        entry.has_secret = false;
    }
    // Proxy passwords and hydrated connection passwords are already plaintext
    // in released .zz files. Only locked inline values need a second decryption.
    let mut connections = Vec::with_capacity(sessions.connections.len());
    for mut saved in sessions.connections {
        if let Some(auth) = &mut saved.auth
            && auth.has_password
        {
            auth.password = decrypt_optional_secret(&crypto, token, &auth.password)?;
            if auth.password.is_none() {
                return Err(StorageError::MissingMasterKey);
            }
            auth.has_password = false;
        }
        connections.push(PreparedSessionConnection {
            name: saved.name.clone(),
            config: saved.config.clone(),
            group_path: saved
                .group_id
                .as_ref()
                .and_then(|id| paths.get(id))
                .cloned(),
            description: saved.description.clone(),
            sort_order: saved.sort_order,
            icon: saved.icon.clone(),
            auth: saved.auth.clone(),
            saved: Some(saved),
        });
    }
    let mut groups = paths.into_values().collect::<Vec<_>>();
    groups.sort();
    groups.dedup();
    Ok(PreparedSessionImport {
        backup: Some(BackupRecords {
            otp_entries,
            proxies: optional_records(snapshot, "proxies")?,
            proxy_groups: optional_records(snapshot, "proxy_groups")?,
        }),
        warnings: Vec::new(),
        custom_icons: sessions.custom_icons,
        groups,
        passwords,
        ssh_keys,
        credentials,
        connections,
        notices: Vec::new(),
    })
}

fn optional_records<T: DeserializeOwned>(
    snapshot: &RawPortableSnapshot,
    key: &'static str,
) -> Result<Vec<T>, StorageError> {
    if snapshot.entities.contains_key(key) {
        read_snapshot_entity(snapshot, key)
    } else {
        Ok(Vec::new())
    }
}

fn wrapped<T: DeserializeOwned>(
    snapshot: &RawPortableSnapshot,
    key: &'static str,
    field: &'static str,
) -> Result<Vec<T>, StorageError> {
    let mut doc: serde_json::Value = read_snapshot_entity(snapshot, key)?;
    let records = doc
        .get_mut(field)
        .ok_or_else(|| StorageError::PortableSnapshotEntity {
            entity: key.to_owned(),
            message: "missing record array".to_owned(),
        })?
        .take();
    Ok(serde_json::from_value(records)?)
}

fn group_paths(groups: &[Group]) -> Result<HashMap<String, Vec<String>>, StorageError> {
    let by_id: HashMap<_, _> = groups
        .iter()
        .map(|group| (group.id.as_str(), group))
        .collect();
    let mut paths = HashMap::new();
    for group in groups {
        let mut segments = Vec::new();
        let mut next = Some(group);
        while let Some(current) = next {
            if segments.len() >= 128 {
                return Err(StorageError::InvalidData(
                    "cyclic or excessively nested backup groups".into(),
                ));
            }
            segments.push(current.name.clone());
            next = current
                .parent_id
                .as_deref()
                .and_then(|id| by_id.get(id))
                .copied();
        }
        segments.reverse();
        if group.id.trim().is_empty() || paths.insert(group.id.clone(), segments).is_some() {
            return Err(StorageError::InvalidData("ambiguous backup group".into()));
        }
    }
    Ok(paths)
}

fn unique_ids<'a>(
    ids: impl Iterator<Item = &'a str>,
) -> Result<HashSet<&'a str>, BackupImportError> {
    let mut seen = HashSet::new();
    for id in ids {
        if id.trim().is_empty() || !seen.insert(id) {
            return Err(BackupImportError::InvalidBackup);
        }
    }
    Ok(seen)
}

fn validate_references(prepared: &PreparedSessionImport) -> Result<(), BackupImportError> {
    use zzclawterm_core::{CredentialAuthSource, PostLoginSend};

    let records = prepared
        .backup
        .as_ref()
        .ok_or(BackupImportError::InvalidBackup)?;
    let accounts = unique_ids(prepared.passwords.iter().map(|entry| entry.id.as_str()))?;
    let keys = unique_ids(prepared.ssh_keys.iter().map(|entry| entry.id.as_str()))?;
    let credentials = unique_ids(prepared.credentials.iter().map(|entry| entry.id.as_str()))?;
    let otp = unique_ids(records.otp_entries.iter().map(|entry| entry.id.as_str()))?;
    let proxies = unique_ids(records.proxies.iter().map(|entry| entry.id.as_str()))?;
    let groups = unique_ids(records.proxy_groups.iter().map(|entry| entry.id.as_str()))?;
    unique_ids(prepared.custom_icons.iter().map(|entry| entry.id.as_str()))?;
    let saved = || {
        prepared
            .connections
            .iter()
            .filter_map(|entry| entry.saved.as_ref())
    };
    let connections = unique_ids(saved().map(|entry| entry.id.as_str()))?;
    let missing = |id: &Option<String>, ids: &HashSet<&str>| {
        id.as_deref()
            .is_some_and(|id| !id.is_empty() && !ids.contains(id))
    };
    for credential in &prepared.credentials {
        let invalid = match credential.auth_source {
            CredentialAuthSource::Account => credential
                .account_id
                .as_deref()
                .is_none_or(|id| !accounts.contains(id)),
            CredentialAuthSource::AccountGroup => {
                credential.account_ids.is_empty()
                    || credential
                        .account_ids
                        .iter()
                        .any(|id| !accounts.contains(id.as_str()))
            }
            CredentialAuthSource::Direct => false,
            CredentialAuthSource::Unsupported(_) => return Err(BackupImportError::InvalidBackup),
        };
        if invalid {
            return Err(BackupImportError::MissingReference);
        }
    }
    for proxy in &records.proxies {
        if missing(&proxy.group_id, &groups) || missing(&proxy.password_id, &accounts) {
            return Err(BackupImportError::MissingReference);
        }
    }
    for entry in saved() {
        if let Some(auth) = entry.auth.as_ref()
            && (missing(&auth.account_id, &accounts)
                || missing(&auth.password_id, &accounts)
                || missing(&auth.key_id, &keys)
                || missing(&auth.otp_id, &otp))
        {
            return Err(BackupImportError::MissingReference);
        }
        if let Some(network) = entry.network.as_ref()
            && (missing(&network.proxy_id, &proxies)
                || missing(&network.proxy_jump_id, &connections))
        {
            return Err(BackupImportError::MissingReference);
        }
        if let Some(post_login) = entry.post_login.as_ref() {
            for candidate in post_login.steps.iter().flat_map(|step| &step.candidates) {
                let invalid = match &candidate.send {
                    PostLoginSend::Otp { otp_id } => !otp.contains(otp_id.as_str()),
                    PostLoginSend::Password {
                        credential_id,
                        account_id,
                    } => {
                        !credentials.contains(credential_id.as_str())
                            || missing(account_id, &accounts)
                    }
                    PostLoginSend::Literal(_) => false,
                };
                if invalid {
                    return Err(BackupImportError::MissingReference);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
