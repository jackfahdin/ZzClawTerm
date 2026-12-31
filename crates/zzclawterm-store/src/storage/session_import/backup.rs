//! Keep imported references local to the selected backup. New auxiliary ids
//! are assigned before merging so a retained local field is never remapped.

use std::collections::{HashMap, HashSet};

use redb::{ReadableTable as _, WriteTransaction};
use zzclawterm_core::session_import::BackupRecords;
use zzclawterm_core::{
    CredentialAuthSource, CredentialCrypto, PostLoginSend, SavedConnection, SavedCredential,
};

use super::report::{ImportOutcome, ImportOutcomeResult, ImportOutcomeTarget};
use crate::storage::{
    OTP_ACCOUNTS_TABLE, OTP_PREFIX, PROXIES_TABLE, PROXY_PREFIX, PROXY_SECRET_PREFIX,
    SETTINGS_PROXY_GROUPS, SETTINGS_TABLE, StorageError, deserialize_json, encrypt_optional_secret,
    entity_key, write_json_in_txn,
};

type IdMap = HashMap<String, String>;

fn assign_id(links: &mut IdMap, id: &mut String) {
    let new = uuid::Uuid::new_v4().to_string();
    links.insert(std::mem::replace(id, new.clone()), new);
}

#[derive(Default)]
pub(super) struct BackupLinks {
    otp: IdMap,
    proxies: IdMap,
    credentials: IdMap,
}

impl BackupLinks {
    pub(super) fn new(records: &mut BackupRecords, accounts: &IdMap) -> Self {
        let mut links = Self::default();
        let mut groups = IdMap::new();
        for group in &mut records.proxy_groups {
            assign_id(&mut groups, &mut group.id);
        }
        for proxy in &mut records.proxies {
            assign_id(&mut links.proxies, &mut proxy.id);
            proxy.group_id = proxy
                .group_id
                .as_ref()
                .and_then(|id| groups.get(id))
                .cloned();
            proxy.password_id = proxy
                .password_id
                .as_ref()
                .and_then(|id| accounts.get(id))
                .cloned();
        }
        for otp in &mut records.otp_entries {
            assign_id(&mut links.otp, &mut otp.id);
        }
        links
    }

    /// A native backup explicitly records account bindings, including groups.
    /// Never copy a deselected account's secret into an independent credential.
    pub(super) fn resolve_credentials(
        &mut self,
        entries: Vec<SavedCredential>,
        accounts: &IdMap,
        stored: &[SavedCredential],
        outcomes: &mut Vec<ImportOutcome>,
    ) -> Vec<SavedCredential> {
        let mut next = stored
            .iter()
            .map(|entry| entry.sort_order)
            .max()
            .unwrap_or(-1);
        let mut write = Vec::new();
        for (index, mut entry) in entries.into_iter().enumerate() {
            let keep = match entry.auth_source {
                CredentialAuthSource::Account => {
                    entry.account_id = entry
                        .account_id
                        .as_ref()
                        .and_then(|id| accounts.get(id))
                        .cloned();
                    entry.account_ids.clear();
                    entry.account_id.is_some()
                }
                CredentialAuthSource::AccountGroup => {
                    let mut seen = HashSet::new();
                    entry.account_id = None;
                    entry.account_ids = entry
                        .account_ids
                        .iter()
                        .filter_map(|id| accounts.get(id))
                        .filter(|id| seen.insert(*id))
                        .cloned()
                        .collect();
                    if entry.account_ids.len() == 1 {
                        entry.account_id = entry.account_ids.pop();
                        entry.auth_source = CredentialAuthSource::Account;
                        true
                    } else {
                        !entry.account_ids.is_empty()
                    }
                }
                CredentialAuthSource::Direct => {
                    entry.account_id = None;
                    entry.account_ids.clear();
                    true
                }
                CredentialAuthSource::Unsupported(_) => false,
            };
            let name = entry.name.clone();
            let result = if keep {
                next = next.saturating_add(1);
                entry.sort_order = next;
                assign_id(&mut self.credentials, &mut entry.id);
                let id = entry.id.clone();
                write.push(entry);
                ImportOutcomeResult::Created { id }
            } else {
                ImportOutcomeResult::Skipped
            };
            outcomes.push(ImportOutcome {
                target: ImportOutcomeTarget::Autofill,
                index,
                name,
                result,
            });
        }
        write
    }

    pub(super) fn remap(&self, connection: &mut SavedConnection, accounts: &IdMap) -> usize {
        if let Some(auth) = &mut connection.auth {
            auth.otp_id = auth
                .otp_id
                .as_ref()
                .and_then(|id| self.otp.get(id))
                .cloned();
        }
        if let Some(network) = &mut connection.network {
            network.proxy_id = network
                .proxy_id
                .as_ref()
                .and_then(|id| self.proxies.get(id))
                .cloned();
        }
        let Some(login) = &mut connection.post_login else {
            return 0;
        };
        let mut dropped = 0;
        for step in &mut login.steps {
            step.candidates.retain_mut(|candidate| {
                let mapped = match &mut candidate.send {
                    PostLoginSend::Password {
                        credential_id,
                        account_id,
                    } => {
                        if let Some(id) = self.credentials.get(credential_id) {
                            *credential_id = id.clone();
                            match account_id {
                                Some(id) => remap_id(id, accounts),
                                None => true,
                            }
                        } else {
                            false
                        }
                    }
                    PostLoginSend::Otp { otp_id } => remap_id(otp_id, &self.otp),
                    PostLoginSend::Literal(_) => true,
                };
                if !mapped {
                    dropped += 1;
                }
                mapped
            });
        }
        if dropped != 0 {
            // Do not run later steps against a prompt that is no longer answered.
            login.set_active_mode(false, true);
            login.steps.retain(|step| !step.candidates.is_empty());
        }
        dropped
    }
}

fn remap_id(id: &mut String, map: &IdMap) -> bool {
    let Some(target) = map.get(id) else {
        return false;
    };
    id.clone_from(target);
    true
}

/// Only follow references from the final records. A skipped connection or a
/// merge retaining its local network cannot silently add a proxy or OTP seed.
pub(super) fn retain_dependencies(records: &mut BackupRecords, connections: &[SavedConnection]) {
    let mut otps = HashSet::new();
    let mut proxies = HashSet::new();
    for connection in connections {
        if let Some(id) = connection
            .auth
            .as_ref()
            .and_then(|auth| auth.otp_id.as_deref())
        {
            otps.insert(id);
        }
        if let Some(id) = connection
            .network
            .as_ref()
            .and_then(|network| network.proxy_id.as_deref())
        {
            proxies.insert(id);
        }
        if let Some(login) = &connection.post_login {
            for candidate in login.steps.iter().flat_map(|step| &step.candidates) {
                if let PostLoginSend::Otp { otp_id } = &candidate.send {
                    otps.insert(otp_id.as_str());
                }
            }
        }
    }
    records
        .otp_entries
        .retain(|entry| otps.contains(entry.id.as_str()));
    records
        .proxies
        .retain(|proxy| proxies.contains(proxy.id.as_str()));
    let groups = records
        .proxies
        .iter()
        .filter_map(|proxy| proxy.group_id.as_deref())
        .collect::<HashSet<_>>();
    records
        .proxy_groups
        .retain(|group| groups.contains(group.id.as_str()));
}

pub(super) fn encrypt(
    records: &mut BackupRecords,
    crypto: &CredentialCrypto,
    master_key: Option<&str>,
) -> Result<(), StorageError> {
    for entry in &mut records.otp_entries {
        entry.secret = encrypt_optional_secret(crypto, master_key, &entry.secret)?;
    }
    for proxy in &mut records.proxies {
        proxy.password = encrypt_optional_secret(crypto, master_key, &proxy.password)?
            .map(|secret| format!("{PROXY_SECRET_PREFIX}{}", secret.expose_secret()).into());
    }
    Ok(())
}

pub(super) fn write(txn: &WriteTransaction, records: &BackupRecords) -> Result<(), StorageError> {
    for otp in &records.otp_entries {
        write_json_in_txn(
            txn,
            OTP_ACCOUNTS_TABLE,
            &entity_key(OTP_PREFIX, &otp.id),
            otp,
        )?;
    }
    for proxy in &records.proxies {
        write_json_in_txn(
            txn,
            PROXIES_TABLE,
            &entity_key(PROXY_PREFIX, &proxy.id),
            proxy,
        )?;
    }
    if !records.proxy_groups.is_empty() {
        // Append to the raw document, retaining future fields of existing groups.
        let mut document: serde_json::Value = {
            let table = txn.open_table(SETTINGS_TABLE)?;
            table
                .get(SETTINGS_PROXY_GROUPS)?
                .map(|raw| deserialize_json(raw.value()))
                .transpose()?
                .unwrap_or_else(|| serde_json::json!({}))
        };
        let groups = document
            .as_object_mut()
            .and_then(|fields| {
                fields
                    .entry("groups")
                    .or_insert_with(|| serde_json::json!([]))
                    .as_array_mut()
            })
            .ok_or_else(|| StorageError::InvalidData("invalid proxy group document".into()))?;
        for group in &records.proxy_groups {
            groups.push(serde_json::to_value(group)?);
        }
        write_json_in_txn(txn, SETTINGS_TABLE, SETTINGS_PROXY_GROUPS, &document)?;
    }
    Ok(())
}

pub(super) fn reuse_icon(
    txn: &WriteTransaction,
    icon: &zzclawterm_core::models::sessions::ConnectionCustomIcon,
) -> Result<bool, StorageError> {
    let table = txn.open_table(crate::storage::CONNECTIONS_TABLE)?;
    let key = entity_key("connection_custom_icons/", &icon.id);
    let Some(row) = table.get(key.as_str())? else {
        return Ok(false);
    };
    let stored: zzclawterm_core::models::sessions::ConnectionCustomIcon =
        deserialize_json(row.value())?;
    if stored.data_url != icon.data_url {
        return Err(StorageError::InvalidData(
            "backup icon conflicts with a stored image".into(),
        ));
    }
    Ok(true)
}
