mod backup;
mod catalog;
pub(super) mod report;
mod resolution;
mod write;

use self::report::{
    ImportCommitReport, ImportCommitSummary, ImportOutcome, ImportOutcomeResult,
    ImportOutcomeTarget, ImportProgress, ImportProgressPhase,
};
use self::resolution::{remap_login, resolve, resolve_credentials};
use self::write::{restore_inline_password, write_record};
use std::collections::{HashMap, HashSet};
use zzclawterm_core::session_import::credential_plan::{
    CredentialAction, CredentialPlan, password_has_secret, plan_credentials, ssh_key_has_secret,
};
use zzclawterm_core::session_import::dedupe::{
    CatalogFingerprint, ImportAction, ImportPlan, merge_connection, replace_connection,
};
use zzclawterm_core::{
    Group, PreparedSessionConnection, PreparedSessionImport, SavedConnection, SavedCredential,
    SavedPassword, SecretString, SshKey,
};

use super::vault::bump_ssh_key_revision;
use super::{
    CREDENTIAL_PREFIX, CREDENTIALS_TABLE, ConnectionStore, LEGACY_TEXT_MASTER_KEY, META_MASTER_KEY,
    META_TABLE, PASSWORD_PREFIX, SSH_KEY_PREFIX, StorageError, TEXT_DOCS_TABLE,
    connection_inline_password_requires_encryption, entity_key, prepare_connections_for_storage,
    remove_connection_indexes_for_ids, save_connection_with_clean_indexes_in_txn,
    save_group_in_txn, write_json_in_txn,
};

impl ConnectionStore {
    pub fn commit_session_import(
        &self,
        prepared: PreparedSessionImport,
    ) -> Result<usize, StorageError> {
        let plan = ImportPlan::import_all(prepared.connections.len());
        Ok(self
            .commit_session_import_with_plan(prepared, plan, None)?
            .imported)
    }

    /// Commit a prepared import while honouring the user's duplicate decisions.
    ///
    /// `expected_catalog` is the fingerprint the plan was computed from. A
    /// mismatch means another writer touched the catalog while the user was
    /// deciding, so the whole import is rejected instead of overwriting newer
    /// data with stale decisions.
    pub fn commit_session_import_with_plan(
        &self,
        prepared: PreparedSessionImport,
        plan: ImportPlan,
        expected_catalog: Option<CatalogFingerprint>,
    ) -> Result<ImportCommitSummary, StorageError> {
        Ok(self
            .commit_import_plan(prepared, plan, None, expected_catalog, &mut |_| {})?
            .summary)
    }

    /// Commit a prepared import while honouring both duplicate plans.
    ///
    /// `credential_plan` resolves accounts and SSH keys; `None` keeps the legacy
    /// behaviour of reusing exact account matches. `progress` is invoked
    /// from the writing thread with coarse stage updates so the wizard can show
    /// a progress bar without a second transaction.
    pub fn commit_import_plan(
        &self,
        mut prepared: PreparedSessionImport,
        plan: ImportPlan,
        credential_plan: Option<CredentialPlan>,
        expected_catalog: Option<CatalogFingerprint>,
        progress: &mut dyn FnMut(ImportProgress),
    ) -> Result<ImportCommitReport, StorageError> {
        let mut summary = ImportCommitSummary::default();
        let mut outcomes = Vec::new();
        let count = prepared.connections.len();
        if plan.entries.len() != count {
            return Err(StorageError::InvalidData(
                "import plan does not match the prepared connections".to_string(),
            ));
        }
        progress(ImportProgress {
            phase: ImportProgressPhase::Preparing,
            done: 0,
            total: count,
        });

        let (catalog, stored_credentials) = self.load_import_catalog()?;
        let fingerprint = catalog.fingerprint();
        if expected_catalog.is_some_and(|expected| expected != fingerprint)
            || (plan.fingerprint != CatalogFingerprint::default()
                && plan.fingerprint != fingerprint)
            || credential_plan
                .as_ref()
                .is_some_and(|decisions| decisions.fingerprint != fingerprint)
        {
            return Err(StorageError::StaleImportPlan);
        }
        let decisions = credential_plan.unwrap_or_else(|| {
            let mut defaults = plan_credentials(&prepared, &catalog);
            for entry in &mut defaults.entries {
                if let CredentialAction::Merge(existing) = &entry.action {
                    entry.action = CredentialAction::Reuse(existing.clone());
                }
            }
            defaults
        });
        let Some((accounts, keys)) = decisions.entries.split_at_checked(prepared.passwords.len())
        else {
            return Err(StorageError::StaleImportPlan);
        };

        let mut groups = catalog.groups.clone();
        let existing_group_count = groups.len();
        let mut path_map = build_group_path_map(&groups);
        let mut next_sort = groups
            .iter()
            .map(|group| group.sort_order)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        // Groups are materialised only for connections this commit really
        // writes: a folder whose every connection was skipped or left
        // unchecked must not be left behind empty.
        fn resolve_group(
            groups: &mut Vec<Group>,
            path_map: &mut HashMap<Vec<String>, String>,
            next_sort: &mut i32,
            group_path: Option<&Vec<String>>,
        ) -> Option<String> {
            group_path.and_then(|segments| ensure_group_path(groups, path_map, next_sort, segments))
        }

        // Imported accounts keyed by their source id: a credential whose
        // account is not written still needs that account's login to fill
        // itself in.
        let source_accounts: HashMap<String, SavedPassword> = prepared
            .passwords
            .iter()
            .map(|password| (password.id.clone(), password.clone()))
            .collect();
        let (passwords, password_links) = resolve(
            prepared.passwords,
            &catalog.passwords,
            accounts,
            &mut summary,
            &mut outcomes,
        )?;
        // Accounts a credential may legitimately point at once this import is
        // written: the stored ones plus the ones this commit creates. A plan
        // entry can name a record that is gone by the time we commit, and a
        // credential must never be linked to an account that does not exist.
        // The records themselves travel along because the link needs their
        // login, not just their id.
        let linked_accounts: HashMap<&str, &SavedPassword> = catalog
            .passwords
            .iter()
            .chain(passwords.iter())
            .map(|password| (password.id.as_str(), password))
            .collect();
        let (ssh_keys, key_links) = resolve(
            prepared.ssh_keys,
            &catalog.ssh_keys,
            keys,
            &mut summary,
            &mut outcomes,
        )?;
        let mut backup_links = prepared
            .backup
            .as_mut()
            .map(|records| backup::BackupLinks::new(records, &password_links.mapped));
        let credentials = if let Some(links) = &mut backup_links {
            links.resolve_credentials(
                std::mem::take(&mut prepared.credentials),
                &password_links.mapped,
                &stored_credentials,
                &mut outcomes,
            )
        } else {
            resolve_credentials(
                std::mem::take(&mut prepared.credentials),
                &password_links.mapped,
                &password_links.unlinked,
                &stored_credentials,
                &source_accounts,
                &linked_accounts,
                &mut outcomes,
            )
        };
        summary.autofill_credentials = credentials.len();
        progress(ImportProgress {
            phase: ImportProgressPhase::Credentials,
            done: outcomes.len(),
            total: outcomes.len(),
        });

        let existing_by_id: HashMap<String, SavedConnection> = catalog
            .connections
            .into_iter()
            .map(|connection| (connection.id.clone(), connection))
            .collect();

        let mut connections: Vec<SavedConnection> = Vec::with_capacity(count);
        let mut final_ids: HashMap<String, String> = HashMap::new();
        let mut skipped_ids: HashSet<String> = HashSet::new();
        let mut updated = HashSet::new();
        let mut retained_networks = HashSet::new();
        for (index, (connection, entry)) in prepared
            .connections
            .into_iter()
            .zip(plan.entries)
            .enumerate()
        {
            if entry.index != index {
                return Err(StorageError::StaleImportPlan);
            }
            let action = entry.action;
            let display_name = connection.name.clone();
            let PreparedSessionConnection {
                saved,
                name,
                config,
                group_path,
                description,
                sort_order,
                icon,
                auth,
            } = connection;
            let source_id = saved.as_ref().map(|saved| saved.id.clone());
            let mut imported = match saved {
                Some(mut saved) => {
                    saved.id = uuid::Uuid::new_v4().to_string();
                    saved.group_id = None;
                    saved.name = name;
                    saved.config = config;
                    saved.tree_order = None;
                    saved.description = description;
                    saved.sort_order = sort_order;
                    saved.icon = icon;
                    saved.auth = auth;
                    saved
                }
                None => SavedConnection {
                    extensions: Default::default(),
                    tags: Vec::new(),
                    id: uuid::Uuid::new_v4().to_string(),
                    name,
                    config,
                    group_id: None,
                    description,
                    tree_order: None,
                    sort_order,
                    icon,
                    icon_auto_detect: None,
                    auth,
                    network: None,
                    post_login: None,
                    recording: None,
                    ssh_algorithms: None,
                    allow_short_rsa_host_keys: false,
                    ssh_compatibility_mode: false,
                    ssh_profile: Default::default(),
                    terminal_type: None,
                    sftp: Default::default(),
                    asset: None,
                    created_at_ms: None,
                    updated_at_ms: None,
                    last_used_at_ms: None,
                },
            };
            if action != ImportAction::Skip
                && let Some(auth) = imported.auth.as_mut()
            {
                summary.dropped_credentials += remap_login(auth, &password_links, &key_links);
            }
            if action != ImportAction::Skip
                && let Some(links) = &backup_links
            {
                summary.dropped_credentials += links.remap(&mut imported, &password_links.mapped);
            }
            let target = entry.primary().map(|candidate| &candidate.existing_id);
            let existing = target.and_then(|id| existing_by_id.get(id));
            if matches!(action, ImportAction::Merge | ImportAction::Replace) {
                let stored = existing.ok_or(StorageError::StaleImportPlan)?;
                if !updated.insert(stored.id.clone()) {
                    return Err(StorageError::InvalidData(
                        "multiple updates to the same connection".into(),
                    ));
                }
            }
            let (final_connection, final_action) = match (action, existing) {
                (ImportAction::Skip, _) => {
                    summary.skipped += 1;
                    outcomes.push(ImportOutcome {
                        target: ImportOutcomeTarget::Connection,
                        index,
                        name: display_name,
                        result: ImportOutcomeResult::Skipped,
                    });
                    if let Some(id) = source_id {
                        let resolved = existing.map(|stored| stored.id.clone());
                        match resolved {
                            // The duplicate is still stored, so proxy chains that
                            // pointed at the skipped entry can keep working.
                            Some(existing_id) => {
                                final_ids.insert(id, existing_id);
                            }
                            None => {
                                skipped_ids.insert(id);
                            }
                        }
                    }
                    continue;
                }
                (ImportAction::Merge, Some(existing)) => {
                    if entry
                        .primary()
                        .is_some_and(|candidate| !candidate.differing_fields.is_empty())
                    {
                        summary.field_diffs += 1;
                    }
                    let existing_group = existing.group_id.clone();
                    let mut merged = merge_connection(existing, &imported);
                    if existing.network.is_some() {
                        retained_networks.insert(merged.id.clone());
                    }
                    merged.group_id = match existing_group {
                        Some(group_id) => Some(group_id),
                        None => resolve_group(
                            &mut groups,
                            &mut path_map,
                            &mut next_sort,
                            group_path.as_ref(),
                        ),
                    };

                    (merged, ImportAction::Merge)
                }
                (ImportAction::Replace, Some(existing)) => {
                    imported.group_id = resolve_group(
                        &mut groups,
                        &mut path_map,
                        &mut next_sort,
                        group_path.as_ref(),
                    );
                    let previous_group = existing.group_id.clone();
                    let mut replaced = replace_connection(existing, &imported);
                    replaced
                        .retain_extensions_from(existing)
                        .map_err(|error| StorageError::InvalidData(error.into()))?;
                    if replaced.group_id != previous_group {
                        summary.moved_groups += 1;
                    }

                    (replaced, ImportAction::Replace)
                }
                _ => {
                    imported.group_id = resolve_group(
                        &mut groups,
                        &mut path_map,
                        &mut next_sort,
                        group_path.as_ref(),
                    );
                    (imported, ImportAction::Create)
                }
            };

            match final_action {
                ImportAction::Create => summary.imported += 1,
                ImportAction::Merge => summary.merged += 1,
                ImportAction::Replace => summary.replaced += 1,
                ImportAction::Skip => {}
            }
            let result = match final_action {
                ImportAction::Create => ImportOutcomeResult::Created {
                    id: final_connection.id.clone(),
                },
                ImportAction::Merge => ImportOutcomeResult::Merged {
                    id: final_connection.id.clone(),
                },
                ImportAction::Replace => ImportOutcomeResult::Replaced {
                    id: final_connection.id.clone(),
                },
                ImportAction::Skip => ImportOutcomeResult::Skipped,
            };
            outcomes.push(ImportOutcome {
                target: ImportOutcomeTarget::Connection,
                index,
                name: display_name,
                result,
            });
            if let Some(id) = source_id {
                final_ids.insert(id, final_connection.id.clone());
            }
            connections.push(final_connection);
            if index % 64 == 0 {
                progress(ImportProgress {
                    phase: ImportProgressPhase::Sessions,
                    done: index,
                    total: count,
                });
            }
        }
        progress(ImportProgress {
            phase: ImportProgressPhase::Sessions,
            done: count,
            total: count,
        });

        for connection in &mut connections {
            if retained_networks.contains(&connection.id) {
                continue;
            }
            let Some(network) = connection.network.as_mut() else {
                continue;
            };
            let Some(proxy_jump_id) = network.proxy_jump_id.clone() else {
                continue;
            };
            if let Some(mapped) = final_ids.get(&proxy_jump_id) {
                network.proxy_jump_id = Some(mapped.clone());
            } else if skipped_ids.contains(&proxy_jump_id) {
                network.proxy_jump_id = None;
                summary.proxy_downgraded += 1;
            }
        }

        progress(ImportProgress {
            phase: ImportProgressPhase::Proxy,
            done: connections.len(),
            total: connections.len(),
        });

        let crypto = self.credential_crypto()?;
        if let Some(records) = &mut prepared.backup {
            backup::retain_dependencies(records, &connections);
            let icons = connections
                .iter()
                .filter_map(|connection| connection.icon.as_deref())
                .collect::<HashSet<_>>();
            prepared
                .custom_icons
                .retain(|icon| icons.contains(icon.id.as_str()));
        }
        let needs_master_key = prepared.backup.as_ref().is_some_and(|records| {
            records.otp_entries.iter().any(|otp| otp.secret.is_some())
                || records.proxies.iter().any(|proxy| proxy.password.is_some())
        }) || passwords.iter().any(password_has_secret)
            || ssh_keys.iter().any(ssh_key_has_secret)
            || credentials.iter().any(credential_has_secret)
            || connections
                .iter()
                .any(connection_inline_password_requires_encryption);
        let existing_master_key = self.load_master_key_token()?;
        let generated_master_key = if needs_master_key && existing_master_key.is_none() {
            Some(crypto.generate_master_key_token()?)
        } else {
            None
        };
        let master_key = existing_master_key
            .as_deref()
            .or(generated_master_key.as_deref());
        if let Some(records) = &mut prepared.backup {
            backup::encrypt(records, &crypto, master_key)?;
        }
        let passwords = passwords
            .into_iter()
            .map(|entry| prepare_password(entry, &crypto, master_key))
            .collect::<Result<Vec<_>, _>>()?;
        let ssh_keys = ssh_keys
            .into_iter()
            .map(|entry| prepare_ssh_key(entry, &crypto, master_key))
            .collect::<Result<Vec<_>, _>>()?;
        let credentials = credentials
            .into_iter()
            .map(|entry| prepare_credential(entry, &crypto, master_key))
            .collect::<Result<Vec<_>, _>>()?;
        let mut prepared_connections =
            prepare_connections_for_storage(&connections, &crypto, master_key)?;

        progress(ImportProgress {
            phase: ImportProgressPhase::Committing,
            done: 0,
            total: prepared_connections.len(),
        });
        let txn = self.db.begin_write()?;
        // Redb serializes writers. Recheck the last committed snapshot only
        // after acquiring the write lock, including a first-use master key
        // created by another operation during preparation.
        if self.import_catalog()?.fingerprint() != fingerprint
            || self.load_master_key_token()? != existing_master_key
        {
            return Err(StorageError::StaleImportPlan);
        }
        if let Some(token) = generated_master_key.as_deref() {
            txn.open_table(META_TABLE)?.insert(META_MASTER_KEY, token)?;
            txn.open_table(TEXT_DOCS_TABLE)?
                .insert(LEGACY_TEXT_MASTER_KEY, token)?;
        }
        for password in &passwords {
            write_record(
                &txn,
                PASSWORD_PREFIX,
                password,
                password_links.merged.contains(&password.id),
            )?;
        }
        for key in &ssh_keys {
            write_record(
                &txn,
                SSH_KEY_PREFIX,
                key,
                key_links.merged.contains(&key.id),
            )?;
        }
        for credential in &credentials {
            write_json_in_txn(
                &txn,
                CREDENTIALS_TABLE,
                &entity_key(CREDENTIAL_PREFIX, &credential.id),
                credential,
            )?;
        }
        if let Some(records) = &prepared.backup {
            backup::write(&txn, records)?;
        }
        for group in &groups[existing_group_count..] {
            save_group_in_txn(&txn, group)?;
        }
        for icon in &prepared.custom_icons {
            if prepared.backup.is_some() && backup::reuse_icon(&txn, icon)? {
                continue;
            }
            write_json_in_txn(
                &txn,
                super::CONNECTIONS_TABLE,
                &entity_key("connection_custom_icons/", &icon.id),
                icon,
            )?;
        }
        let writing = prepared_connections
            .iter()
            .map(|entry| entry.0.id.as_str())
            .collect();
        remove_connection_indexes_for_ids(&txn, &writing)?;
        for connection in &mut prepared_connections {
            restore_inline_password(&txn, &mut connection.0)?;
            save_connection_with_clean_indexes_in_txn(&txn, connection)?;
        }
        txn.commit()?;
        if !passwords.is_empty()
            || !credentials.is_empty()
            || prepared
                .backup
                .as_ref()
                .is_some_and(|records| !records.otp_entries.is_empty())
        {
            self.invalidate_credential_inputs();
        }
        if !ssh_keys.is_empty() {
            bump_ssh_key_revision();
        }
        Ok(ImportCommitReport { summary, outcomes })
    }
}

fn prepare_password(
    mut entry: SavedPassword,
    crypto: &zzclawterm_core::CredentialCrypto,
    master_key: Option<&str>,
) -> Result<SavedPassword, StorageError> {
    entry.password = match entry.password.as_ref().map(SecretString::expose_secret) {
        Some(value) if !value.is_empty() => Some(
            crypto
                .encrypt_secret(master_key.ok_or(StorageError::MissingMasterKey)?, value)?
                .into(),
        ),
        _ => None,
    };
    entry.has_password = entry.password.is_some();
    Ok(entry)
}

fn prepare_ssh_key(
    mut entry: SshKey,
    crypto: &zzclawterm_core::CredentialCrypto,
    master_key: Option<&str>,
) -> Result<SshKey, StorageError> {
    entry.key = encrypt_import_secret(entry.key, crypto, master_key)?;
    entry.cert = encrypt_import_secret(entry.cert, crypto, master_key)?;
    // Passphrases are byte-sensitive, including all-space values.
    entry.passphrase = super::encrypt_optional_secret(crypto, master_key, &entry.passphrase)?;
    entry.key_file_path = None;
    entry.cert_file_path = None;
    entry.has_key_data = entry.key.is_some();
    entry.has_cert_data = entry.cert.is_some();
    Ok(entry)
}

/// True when a credential stores a secret of its own, which only standalone
/// credentials do: an account-linked one keeps the secret on the account.
fn credential_has_secret(entry: &SavedCredential) -> bool {
    entry.auth_source.is_direct()
        && entry
            .password
            .as_ref()
            .is_some_and(|value| !value.is_empty())
}

/// Encrypt what a standalone credential carries; an account-linked credential
/// must never keep a secret of its own.
fn prepare_credential(
    mut entry: SavedCredential,
    crypto: &zzclawterm_core::CredentialCrypto,
    master_key: Option<&str>,
) -> Result<SavedCredential, StorageError> {
    if !entry.auth_source.is_direct() {
        entry.password = None;
        entry.has_password = false;
        return Ok(entry);
    }
    entry.password = super::encrypt_optional_secret(crypto, master_key, &entry.password)?;
    entry.has_password = entry.password.is_some();
    Ok(entry)
}

fn encrypt_import_secret(
    value: Option<SecretString>,
    crypto: &zzclawterm_core::CredentialCrypto,
    master_key: Option<&str>,
) -> Result<Option<SecretString>, StorageError> {
    let Some(value) = value.filter(|value| !value.expose_secret().trim().is_empty()) else {
        return Ok(None);
    };
    Ok(Some(
        crypto
            .encrypt_secret(
                master_key.ok_or(StorageError::MissingMasterKey)?,
                value.expose_secret(),
            )?
            .into(),
    ))
}

fn build_group_path(groups: &[Group], id: &str) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = id;
    let mut visited = HashSet::new();
    loop {
        if !visited.insert(current.to_string()) {
            break;
        }
        let Some(group) = groups.iter().find(|group| group.id == current) else {
            break;
        };
        segments.push(group.name.clone());
        let Some(parent_id) = group.parent_id.as_deref() else {
            break;
        };
        current = parent_id;
    }
    segments.reverse();
    segments
}

fn build_group_path_map(groups: &[Group]) -> HashMap<Vec<String>, String> {
    groups
        .iter()
        .map(|group| (build_group_path(groups, &group.id), group.id.clone()))
        .collect()
}

fn ensure_group_path(
    groups: &mut Vec<Group>,
    path_map: &mut HashMap<Vec<String>, String>,
    next_sort: &mut i32,
    segments: &[String],
) -> Option<String> {
    if segments.is_empty() {
        return None;
    }

    let mut leaf_id = String::new();
    for depth in 1..=segments.len() {
        let prefix = segments[..depth].to_vec();
        if let Some(existing) = path_map.get(&prefix) {
            leaf_id.clone_from(existing);
            continue;
        }
        let id = uuid::Uuid::new_v4().to_string();
        let parent_id = (depth > 1)
            .then(|| path_map.get(&segments[..depth - 1]).cloned())
            .flatten();
        groups.push(Group {
            id: id.clone(),
            name: segments[depth - 1].clone(),
            parent_id,
            tree_order: None,
            sort_order: *next_sort,
            created_at_ms: None,
            updated_at_ms: None,
        });
        *next_sort = next_sort.saturating_add(1);
        path_map.insert(prefix, id.clone());
        leaf_id = id;
    }
    Some(leaf_id)
}

#[cfg(test)]
mod tests {
    use zzclawterm_core::session_import::{SessionImportError, prepare_session_import};
    use zzclawterm_core::{
        AiExecutionProfile, ConnectionAuth, ConnectionNetwork, ConnectionPasswordSource,
        ConnectionType, ConnectionUsernameSource, CredentialAuthSource, PreparedSessionConnection,
        PreparedSessionImport, SavedConnection, SavedCredential, SavedPassword,
    };

    use super::{
        ConnectionStore, ImportOutcomeResult, ImportOutcomeTarget, ImportProgressPhase,
        META_MASTER_KEY, META_TABLE,
    };
    use crate::StorageError;
    use zzclawterm_core::session_import::credential_plan::{CredentialAction, plan_credentials};
    use zzclawterm_core::session_import::dedupe::{ImportAction, plan_import};

    fn mobaxterm_fixture(root: &std::path::Path) -> std::path::PathBuf {
        std::fs::create_dir_all(root).unwrap();
        let path = root.join("MobaXterm.ini");
        std::fs::write(&path, "[Sesspass]\n[Credentials]\nprod=deploy:Lw+8ew2leHRCfHlGFP0SMA==\n[Bookmarks]\nSubRep=Imported\\Moba\nA=#109#0%a.example%22%[prod]%\nB=#91#0%b.example%3389%[prod]%\n").unwrap();
        path
    }

    fn prepare_mobaxterm(path: &std::path::Path) -> PreparedSessionImport {
        zzclawterm_core::session_import::prepare_session_import_with_options(
            path,
            zzclawterm_core::session_import::SessionImportOptions {
                mobaxterm_master_password: Some("synthetic-master"),
                ..zzclawterm_core::session_import::SessionImportOptions::default()
            },
        )
        .unwrap()
    }

    #[test]
    fn mobaxterm_import_reopens_encrypted_accounts_with_shared_ssh_and_rdp_references() {
        let dir =
            zzclawterm_core::test_support::TestTempDir::new("zzclawterm-mobaxterm-store-roundtrip");
        let path = mobaxterm_fixture(dir.path());
        let prepared = prepare_mobaxterm(&path);
        let account_id = prepared.passwords[0].id.clone();
        let store = ConnectionStore::open(dir.path()).unwrap();
        assert_eq!(store.commit_session_import(prepared).unwrap(), 2);
        drop(store);
        let store = ConnectionStore::open(dir.path()).unwrap();
        let account = store
            .load_decrypted_password_by_id(&account_id)
            .unwrap()
            .unwrap();
        assert_eq!(account.username, "deploy");
        assert_eq!(account.password.as_deref(), Some("synthetic-import"));
        let raw = store.load_password_by_id(&account_id).unwrap().unwrap();
        assert_ne!(raw.password.as_deref(), Some("synthetic-import"));
        assert!(raw.has_password);
        let connections = store.list_connections().unwrap();
        for connection in &connections {
            let auth = connection.auth.as_ref().unwrap();
            assert_eq!(auth.account_id.as_deref(), Some(account_id.as_str()));
            assert_eq!(auth.password_id.as_deref(), Some(account_id.as_str()));
        }
        assert_eq!(store.list_groups().unwrap().len(), 2);
    }

    #[test]
    fn mobaxterm_skipped_password_reopens_real_username_without_creating_accounts() {
        let dir =
            zzclawterm_core::test_support::TestTempDir::new("zzclawterm-mobaxterm-store-skip");
        let path = mobaxterm_fixture(dir.path());
        let prepared = zzclawterm_core::session_import::prepare_session_import_with_options(
            &path,
            zzclawterm_core::session_import::SessionImportOptions {
                mobaxterm_skip_encrypted_credentials: true,
                ..zzclawterm_core::session_import::SessionImportOptions::default()
            },
        )
        .unwrap();
        let store = ConnectionStore::open(dir.path()).unwrap();
        assert_eq!(store.commit_session_import(prepared).unwrap(), 2);
        drop(store);
        let store = ConnectionStore::open(dir.path()).unwrap();
        assert!(store.list_passwords().unwrap().is_empty());
        let connections = store.list_connections().unwrap();
        assert!(
            matches!(&connections[0].config, ConnectionType::Ssh { username, .. } if username == "deploy")
        );
        assert!(
            matches!(&connections[1].config, ConnectionType::Rdp { username, .. } if username == "deploy")
        );
        for connection in &connections {
            let auth = connection.auth.as_ref().unwrap();
            assert!(auth.account_id.is_none());
            assert!(auth.password_id.is_none());
        }
    }

    #[test]
    fn mobaxterm_challenges_and_wrong_password_leave_existing_data_unchanged() {
        let dir =
            zzclawterm_core::test_support::TestTempDir::new("zzclawterm-mobaxterm-store-challenge");
        let path = mobaxterm_fixture(dir.path());
        let store = ConnectionStore::open(dir.path()).unwrap();
        store.commit_session_import(prepared_import()).unwrap();
        assert!(matches!(
            prepare_session_import(&path),
            Err(SessionImportError::MobaXtermMasterPasswordRequired)
        ));
        assert!(matches!(
            zzclawterm_core::session_import::prepare_session_import_with_options(
                &path,
                zzclawterm_core::session_import::SessionImportOptions {
                    mobaxterm_master_password: Some("wrong-password"),
                    ..zzclawterm_core::session_import::SessionImportOptions::default()
                }
            ),
            Err(SessionImportError::MobaXtermCredentialDecryptionFailed)
        ));
        assert_eq!(store.list_connections().unwrap().len(), 1);
        assert_eq!(store.list_passwords().unwrap().len(), 1);
        assert_eq!(store.list_groups().unwrap().len(), 1);
    }

    #[test]
    fn mobaxterm_import_rolls_back_all_domains_when_storage_encryption_fails() {
        let dir =
            zzclawterm_core::test_support::TestTempDir::new("zzclawterm-mobaxterm-store-rollback");
        let path = mobaxterm_fixture(dir.path());
        let store = ConnectionStore::open(dir.path()).unwrap();
        let txn = store.db.begin_write().unwrap();
        txn.open_table(META_TABLE)
            .unwrap()
            .insert(META_MASTER_KEY, "invalid-master-key-token")
            .unwrap();
        txn.commit().unwrap();
        assert!(
            store
                .commit_session_import(prepare_mobaxterm(&path))
                .is_err()
        );
        assert!(store.list_connections().unwrap().is_empty());
        assert!(store.list_passwords().unwrap().is_empty());
        assert!(store.list_groups().unwrap().is_empty());
    }

    fn windterm_fixture(root: &std::path::Path) -> std::path::PathBuf {
        let terminal = root.join("profile/terminal");
        std::fs::create_dir_all(&terminal).unwrap();
        std::fs::write(terminal.join("key"), "synthetic-private-key\n").unwrap();
        let path = terminal.join("user.sessions");
        std::fs::write(&path, serde_json::json!([
            {
                "session.protocol": "SSH", "session.target": "password.example", "session.label": "Password",
                "session.group": "Imported > WindTerm",
                "session.autoLogin": r#"{"PasswordEnabled":true,"Password":" import-password "}"#,
            },
            {
                "session.protocol": "SSH", "session.target": "key.example", "session.label": "Key",
                "session.group": "Imported > WindTerm",
                "session.autoLogin": r#"{"Public Key":{"windows.path":"key","windows.pass":" key-passphrase "}}"#,
            },
        ]).to_string()).unwrap();
        path
    }

    #[test]
    fn windterm_import_round_trips_password_key_and_passphrase_through_encrypted_storage() {
        let dir = crate::storage::tests::unique_temp_dir("windterm-import-roundtrip");
        let path = windterm_fixture(&dir);
        let prepared = prepare_session_import(&path).unwrap();
        assert!(prepared.warnings.is_empty());
        let key_id = prepared.ssh_keys[0].id.clone();
        let store = ConnectionStore::open(&dir).unwrap();
        assert_eq!(store.commit_session_import(prepared).unwrap(), 2);
        drop(store);
        let store = ConnectionStore::open(&dir).unwrap();
        let sessions = store.load_sessions().unwrap();
        let password_connection = sessions
            .connections
            .iter()
            .find(|connection| connection.name == "Password")
            .unwrap();
        assert_eq!(
            password_connection
                .auth
                .as_ref()
                .unwrap()
                .password
                .as_deref(),
            Some(" import-password ")
        );
        let record =
            crate::storage::tests::connection_password_record(&store, &password_connection.id);
        assert_ne!(record.password.expose_secret(), " import-password ");
        let key = store
            .load_decrypted_ssh_key_by_id(&key_id)
            .unwrap()
            .unwrap();
        assert_eq!(key.key_data.as_deref(), Some("synthetic-private-key\n"));
        assert_eq!(key.passphrase.as_deref(), Some(" key-passphrase "));
        let stored_key = store.load_ssh_key_by_id(&key_id).unwrap().unwrap();
        assert_ne!(stored_key.key.as_deref(), Some("synthetic-private-key\n"));
        assert_ne!(stored_key.passphrase.as_deref(), Some(" key-passphrase "));
        assert_eq!(sessions.groups.len(), 2);
    }

    #[test]
    fn session_import_preserves_edited_quick_commands_with_conflicting_quickbar_ids() {
        for raw in [
            r#"[{"quick.label":"Original","quick.text":"original","quick.uuid":"existing"}]"#,
            "{invalid",
        ] {
            let dir = crate::storage::tests::unique_temp_dir("windterm-independent-commands");
            let path = windterm_fixture(&dir);
            std::fs::write(path.parent().unwrap().join("quickbar.config"), raw).unwrap();
            let store = ConnectionStore::open(&dir).unwrap();
            let mut config = zzclawterm_core::QuickCommandsConfig::default();
            zzclawterm_core::quick_command_import::merge_import(
                &mut config,
                zzclawterm_core::quick_command_import::parse_zzclawterm_import(
                    r#"[{"id":"existing","label":"Edited","command":"edited script"}]"#,
                )
                .unwrap(),
            )
            .unwrap();
            let before = serde_json::to_value(&config).unwrap();
            store.save_quick_commands(config).unwrap();
            let preview =
                zzclawterm_core::session_import::prepare_windterm_preview(&path, None).unwrap();
            assert_eq!(store.commit_session_import(preview.prepared).unwrap(), 2);
            assert_eq!(
                serde_json::to_value(store.load_quick_commands().unwrap()).unwrap(),
                before
            );
        }
    }

    #[test]
    fn windterm_import_does_not_write_connections_groups_or_keys_when_encryption_fails() {
        let dir = crate::storage::tests::unique_temp_dir("windterm-import-failure");
        let path = windterm_fixture(&dir);
        let store = ConnectionStore::open(&dir).unwrap();
        let txn = store.db.begin_write().unwrap();
        txn.open_table(META_TABLE)
            .unwrap()
            .insert(META_MASTER_KEY, "invalid-master-key-token")
            .unwrap();
        txn.commit().unwrap();
        assert!(
            store
                .commit_session_import(prepare_session_import(&path).unwrap())
                .is_err()
        );
        assert!(store.list_connections().unwrap().is_empty());
        assert!(store.list_groups().unwrap().is_empty());
        assert!(store.list_ssh_keys().unwrap().is_empty());
    }

    #[test]
    fn windterm_master_password_challenge_leaves_storage_untouched() {
        let dir = crate::storage::tests::unique_temp_dir("windterm-import-challenge");
        let path = windterm_fixture(&dir);
        std::fs::write(
            dir.join("profile/user.config"),
            r#"{"application.masterPassword":true,"application.fingerprint":"test"}"#,
        )
        .unwrap();
        let store = ConnectionStore::open(&dir).unwrap();
        assert!(matches!(
            prepare_session_import(&path),
            Err(SessionImportError::WindTermMasterPasswordRequired)
        ));
        assert!(store.list_connections().unwrap().is_empty());
        assert!(store.list_groups().unwrap().is_empty());
        assert!(store.list_ssh_keys().unwrap().is_empty());
    }

    #[test]
    fn a_password_only_edit_invalidates_an_import_preview_without_exposing_the_secret() {
        let dir = crate::storage::tests::unique_temp_dir("import-preview");
        let store = ConnectionStore::open(&dir).unwrap();
        let mut entry = prepared_import().passwords.remove(0);
        let id = store.save_password(entry.clone()).unwrap();
        let before = store.import_catalog().unwrap();
        assert!(before.passwords[0].password.is_none() && before.passwords[0].has_password);
        entry.id = id;
        entry.password = Some("replacement".into());
        store.save_password(entry).unwrap();
        let after = store.import_catalog().unwrap();
        assert_eq!(before.passwords, after.passwords);
        assert_ne!(before.fingerprint(), after.fingerprint());
        drop(store);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn commit_session_import_persists_all_domains_together() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-atomic-success");
        let store = ConnectionStore::open(&dir).expect("open store");

        let count = store
            .commit_session_import(prepared_import())
            .expect("commit import");

        assert_eq!(count, 1);
        assert_eq!(store.list_groups().expect("groups").len(), 1);
        assert_eq!(store.list_connections().expect("connections").len(), 1);
        let passwords = store.list_passwords().expect("passwords");
        assert_eq!(passwords.len(), 1);
        assert!(passwords[0].has_password);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn commit_session_import_keeps_imported_account_references() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-account-link");
        let store = ConnectionStore::open(&dir).expect("open store");
        let mut connection = prepared_saved_ssh("source-account", "Linked", None);
        connection.auth = Some(ConnectionAuth {
            mode: "password".to_string(),
            account_id: Some("account-1".to_string()),
            password_source: Some(ConnectionPasswordSource::Account),
            username_source: Some(ConnectionUsernameSource::Account),
            ..ConnectionAuth::default()
        });
        let prepared = PreparedSessionImport {
            backup: None,
            warnings: Vec::new(),
            custom_icons: Vec::new(),
            groups: Vec::new(),
            passwords: vec![SavedPassword {
                sort_order: 0,
                username: "deploy".to_string(),
                id: "account-1".to_string(),
                name: "jump-host".to_string(),
                password: Some("account-secret".to_string().into()),
                has_password: false,
            }],
            ssh_keys: Vec::new(),
            credentials: Vec::new(),
            connections: vec![connection],
            notices: Vec::new(),
        };

        store
            .commit_session_import(prepared)
            .expect("commit account import");

        let loaded = store.load_sessions().expect("load sessions");
        let auth = loaded.connections[0].auth.as_ref().expect("auth");
        assert_eq!(auth.account_id.as_deref(), Some("account-1"));
        assert_eq!(
            auth.password_source,
            Some(ConnectionPasswordSource::Account)
        );
        let account = store
            .load_decrypted_password_by_id("account-1")
            .expect("load account")
            .expect("account exists");
        assert_eq!(account.username, "deploy");
        assert_eq!(account.password.as_deref(), Some("account-secret"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn commit_session_import_leaves_database_unchanged_when_secret_validation_fails() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-atomic-failure");
        let store = ConnectionStore::open(&dir).expect("open store");
        let txn = store.db.begin_write().expect("write transaction");
        txn.open_table(META_TABLE)
            .expect("meta table")
            .insert(META_MASTER_KEY, "invalid-master-key-token")
            .expect("insert corrupt token");
        txn.commit().expect("commit corrupt token");

        assert!(store.commit_session_import(prepared_import()).is_err());
        assert!(store.list_groups().expect("groups").is_empty());
        assert!(store.list_connections().expect("connections").is_empty());
        assert!(store.list_passwords().expect("passwords").is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn commit_session_import_remaps_proxy_jump_references_atomically() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-id-remap");
        let store = ConnectionStore::open(&dir).expect("open store");
        let jump = prepared_saved_ssh("source-jump", "Jump", None);
        let target = prepared_saved_ssh("source-target", "Target", Some("source-jump"));
        let prepared = PreparedSessionImport {
            backup: None,
            warnings: Vec::new(),
            custom_icons: Vec::new(),
            groups: Vec::new(),
            passwords: Vec::new(),
            ssh_keys: Vec::new(),
            credentials: Vec::new(),
            connections: vec![jump, target],
            notices: Vec::new(),
        };

        store
            .commit_session_import(prepared)
            .expect("commit routed import");

        let connections = store.list_connections().expect("connections");
        let jump = connections
            .iter()
            .find(|value| value.name == "Jump")
            .unwrap();
        let target = connections
            .iter()
            .find(|value| value.name == "Target")
            .unwrap();
        assert_ne!(jump.id, "source-jump");
        assert_ne!(target.id, "source-target");
        assert_eq!(
            target
                .network
                .as_ref()
                .and_then(|network| network.proxy_jump_id.as_deref()),
            Some(jump.id.as_str())
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn commit_session_import_encrypts_connection_inline_password() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-inline-password");
        let store = ConnectionStore::open(&dir).expect("open store");
        let mut connection = prepared_saved_ssh("source-secret", "Secret", None);
        connection.auth = Some(ConnectionAuth {
            mode: "password".to_string(),
            password: Some("import-secret".to_string().into()),
            ..ConnectionAuth::default()
        });
        let prepared = PreparedSessionImport {
            backup: None,
            warnings: Vec::new(),
            custom_icons: Vec::new(),
            groups: Vec::new(),
            passwords: Vec::new(),
            ssh_keys: Vec::new(),
            credentials: Vec::new(),
            connections: vec![connection],
            notices: Vec::new(),
        };

        store
            .commit_session_import(prepared)
            .expect("commit import");

        let loaded = store.load_sessions().expect("load sessions");
        let imported = &loaded.connections[0];
        let auth = imported.auth.as_ref().expect("auth");
        assert_eq!(auth.password.as_deref(), Some("import-secret"));
        assert!(!auth.has_password);
        let record = crate::storage::tests::connection_password_record(&store, &imported.id);
        assert_ne!(record.password.expose_secret(), "import-secret");
        let crypto = store.credential_crypto().expect("crypto");
        let token = store
            .load_master_key_token()
            .expect("load master key")
            .expect("master key");
        assert_eq!(
            crypto
                .decrypt_secret(&token, record.password.expose_secret())
                .expect("decrypt imported password"),
            "import-secret"
        );

        std::fs::remove_dir_all(dir).ok();
    }

    fn prepared_import() -> PreparedSessionImport {
        PreparedSessionImport {
            backup: None,
            warnings: Vec::new(),
            custom_icons: Vec::new(),
            groups: vec![vec!["Imported".to_string()]],
            passwords: vec![SavedPassword {
                sort_order: 0,
                username: String::new(),
                id: "password-1".to_string(),
                name: "Imported password".to_string(),
                password: Some("secret-value".to_string().into()),
                has_password: false,
            }],
            ssh_keys: Vec::new(),
            credentials: Vec::new(),
            connections: vec![PreparedSessionConnection {
                saved: None,
                name: "Imported shell".to_string(),
                config: ConnectionType::LocalTerminal {
                    shell_path: "/bin/sh".to_string(),
                    shell_args: String::new(),
                    working_dir: None,
                    ai_execution_profile: AiExecutionProfile::Auto,
                    encoding: String::new(),
                    dynamic_tab_title: false,
                },
                group_path: Some(vec!["Imported".to_string()]),
                description: None,
                sort_order: 0,
                icon: None,
                auth: None,
            }],
            notices: Vec::new(),
        }
    }

    fn prepared_saved_ssh(
        id: &str,
        name: &str,
        proxy_jump_id: Option<&str>,
    ) -> PreparedSessionConnection {
        let config = ConnectionType::Ssh {
            host: format!("{}.example", name.to_ascii_lowercase()),
            port: 22,
            username: "user".to_string(),
            backspace_mode: "del".to_string(),
            ai_execution_profile: AiExecutionProfile::Auto,
            x11_forwarding: false,
            auth_agent_endpoint: None,
            auth_agent_policy: Default::default(),
            agent_forwarding_config: None,
            legacy_agent_forwarding: None,
            encoding: String::new(),
            dynamic_tab_title: false,
        };
        let auth = ConnectionAuth {
            mode: "agent".to_string(),
            ..ConnectionAuth::default()
        };
        let network = proxy_jump_id.map(|proxy_jump_id| ConnectionNetwork {
            proxy_id: None,
            proxy_jump_id: Some(proxy_jump_id.to_string()),
            host_key_alias: None,
        });
        let saved = SavedConnection {
            id: id.to_string(),
            name: name.to_string(),
            config: config.clone(),
            group_id: None,
            description: None,
            tree_order: None,
            sort_order: 0,
            icon: None,
            icon_auto_detect: None,
            auth: Some(auth.clone()),
            network,
            post_login: None,
            recording: None,
            ssh_algorithms: None,
            allow_short_rsa_host_keys: false,
            ssh_compatibility_mode: false,
            ssh_profile: Default::default(),
            terminal_type: None,
            sftp: Default::default(),
            asset: None,
            created_at_ms: None,
            updated_at_ms: None,
            last_used_at_ms: None,
            extensions: Default::default(),
            tags: Vec::new(),
        };
        PreparedSessionConnection {
            saved: Some(saved),
            name: name.to_string(),
            config,
            group_path: None,
            description: None,
            sort_order: 0,
            icon: None,
            auth: Some(auth),
        }
    }

    fn single_connection(connection: PreparedSessionConnection) -> PreparedSessionImport {
        PreparedSessionImport {
            backup: None,
            warnings: Vec::new(),
            custom_icons: Vec::new(),
            groups: Vec::new(),
            passwords: Vec::new(),
            ssh_keys: Vec::new(),
            credentials: Vec::new(),
            connections: vec![connection],
            notices: Vec::new(),
        }
    }

    #[test]
    fn reimporting_the_same_source_skips_duplicates() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-dedupe-skip");
        let store = ConnectionStore::open(&dir).expect("open store");
        store
            .commit_session_import(single_connection(prepared_saved_ssh("source-a", "A", None)))
            .expect("first import");

        let catalog = store.import_catalog().expect("catalog");
        let prepared = single_connection(prepared_saved_ssh("source-a", "A", None));
        let mut plan = plan_import(&prepared, &catalog);
        assert!(plan.has_duplicates());
        plan.set_all(ImportAction::Skip);

        let summary = store
            .commit_session_import_with_plan(prepared, plan, Some(catalog.fingerprint()))
            .expect("second import");
        assert_eq!(summary.skipped, 1);
        assert_eq!(summary.imported, 0);
        assert_eq!(store.list_connections().expect("connections").len(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_skipped_connection_does_not_leave_its_group_behind() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-skip-empty-group");
        let store = ConnectionStore::open(&dir).expect("open store");
        let prepared = prepared_import();
        let catalog = store.import_catalog().expect("catalog");
        let mut plan = plan_import(&prepared, &catalog);
        plan.set_all(ImportAction::Skip);

        let summary = store
            .commit_session_import_with_plan(prepared, plan, Some(catalog.fingerprint()))
            .expect("skip import");
        assert_eq!(summary.skipped, 1);
        assert!(
            store.list_groups().expect("groups").is_empty(),
            "a folder whose only connection was skipped must not be created"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn only_written_connections_bring_their_folder() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-skip-group-subtree");
        let store = ConnectionStore::open(&dir).expect("open store");
        let mut prepared = prepared_import();
        let mut skipped = prepared.connections[0].clone();
        skipped.name = "Skipped shell".to_string();
        skipped.group_path = Some(vec!["Imported".to_string(), "Skipped".to_string()]);
        prepared.connections.push(skipped);
        prepared
            .groups
            .push(vec!["Imported".to_string(), "Skipped".to_string()]);
        let catalog = store.import_catalog().expect("catalog");
        let mut plan = plan_import(&prepared, &catalog);
        plan.set_all(ImportAction::Create);
        assert!(plan.set_entry(1, ImportAction::Skip));

        let summary = store
            .commit_session_import_with_plan(prepared, plan, Some(catalog.fingerprint()))
            .expect("mixed import");
        assert_eq!(summary.imported, 1);
        assert_eq!(summary.skipped, 1);
        let groups = store.list_groups().expect("groups");
        assert_eq!(groups.len(), 1, "only the written row's folder is created");
        assert_eq!(groups[0].name, "Imported");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn merge_updates_in_place_and_replace_keeps_identity() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-dedupe-merge");
        let store = ConnectionStore::open(&dir).expect("open store");
        store
            .commit_session_import(single_connection(prepared_saved_ssh("source-a", "A", None)))
            .expect("first import");
        let stored = store.list_connections().expect("connections").remove(0);
        let created_at = stored.created_at_ms;

        let merge_input = || {
            let mut connection = prepared_saved_ssh("source-a", "A", None);
            connection.name = "Renamed".to_string();
            connection.description = Some("filled by merge".to_string());
            connection
        };
        let prepared = single_connection(merge_input());
        let catalog = store.import_catalog().expect("catalog");
        let plan = plan_import(&prepared, &catalog);
        assert_eq!(plan.entries[0].action, ImportAction::Merge);
        let summary = store
            .commit_session_import_with_plan(prepared, plan, Some(catalog.fingerprint()))
            .expect("merge import");
        assert_eq!(summary.merged, 1);

        let connections = store.list_connections().expect("connections");
        assert_eq!(connections.len(), 1);
        assert_eq!(connections[0].id, stored.id);
        assert_eq!(connections[0].name, "A");
        assert_eq!(
            connections[0].description.as_deref(),
            Some("filled by merge")
        );

        let mut replace_input = prepared_saved_ssh(&stored.id, "Renamed", None);
        replace_input.description = None;
        let prepared = single_connection(replace_input);
        let catalog = store.import_catalog().expect("catalog");
        let mut plan = plan_import(&prepared, &catalog);
        plan.set_all(ImportAction::Replace);
        assert_eq!(
            plan.entries[0].confidence(),
            Some(zzclawterm_core::session_import::dedupe::DuplicateConfidence::ExactSourceId)
        );
        let summary = store
            .commit_session_import_with_plan(prepared, plan, Some(catalog.fingerprint()))
            .expect("replace import");
        assert_eq!(summary.replaced, 1);

        let connections = store.list_connections().expect("connections");
        assert_eq!(connections.len(), 1);
        assert_eq!(connections[0].id, stored.id);
        assert_eq!(connections[0].name, "Renamed");
        assert_eq!(connections[0].created_at_ms, created_at);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn stale_catalog_fingerprint_rejects_the_commit() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-stale-plan");
        let store = ConnectionStore::open(&dir).expect("open store");
        let prepared = single_connection(prepared_saved_ssh("source-a", "A", None));
        let catalog = store.import_catalog().expect("catalog");
        let plan = plan_import(&prepared, &catalog);

        store
            .commit_session_import(single_connection(prepared_saved_ssh("source-b", "B", None)))
            .expect("concurrent import");

        let result =
            store.commit_session_import_with_plan(prepared, plan, Some(catalog.fingerprint()));
        assert!(matches!(result, Err(StorageError::StaleImportPlan)));
        assert_eq!(store.list_connections().expect("connections").len(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn credential_catalog_change_rejects_a_stale_import_plan() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-stale-credential");
        let store = ConnectionStore::open(&dir).expect("open store");
        let mut prepared = single_connection(prepared_saved_ssh("source", "Imported", None));
        prepared.credentials.push(SavedCredential {
            id: uuid::Uuid::new_v4().to_string(),
            sort_order: 0,
            name: "prod-login".to_string(),
            username: "deploy".to_string(),
            auth_source: CredentialAuthSource::Direct,
            account_id: None,
            account_ids: Vec::new(),
            password: Some("secret".to_string().into()),
            username_prompt_regex: None,
            password_prompt_regex: None,
            enabled: true,
            has_password: true,
        });
        let catalog = store.import_catalog().expect("catalog");
        let plan = plan_import(&prepared, &catalog);
        let credential_plan = plan_credentials(&prepared, &catalog);
        let expected = catalog.fingerprint();

        store
            .save_credential(SavedCredential {
                id: String::new(),
                sort_order: 0,
                name: "created-while-wizard-open".to_string(),
                username: "deploy".to_string(),
                auth_source: CredentialAuthSource::Direct,
                account_id: None,
                account_ids: Vec::new(),
                password: Some("other-secret".to_string().into()),
                username_prompt_regex: None,
                password_prompt_regex: None,
                enabled: true,
                has_password: true,
            })
            .expect("save concurrent credential");

        let result = store.commit_import_plan(
            prepared,
            plan,
            Some(credential_plan),
            Some(expected),
            &mut |_| {},
        );
        assert!(matches!(result, Err(StorageError::StaleImportPlan)));
        assert_eq!(store.list_connections().expect("connections").len(), 0);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn duplicate_accounts_reuse_the_existing_record() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-account-dedupe");
        let store = ConnectionStore::open(&dir).expect("open store");
        store
            .commit_session_import(prepared_import())
            .expect("first import");
        let passwords = store.list_passwords().expect("passwords");
        assert_eq!(passwords.len(), 1);
        let existing_id = passwords[0].id.clone();

        let mut base = prepared_import();
        let mut connection = base.connections.pop().expect("prepared connection");
        connection.name = "Second shell".to_string();
        if let ConnectionType::LocalTerminal { shell_path, .. } = &mut connection.config {
            *shell_path = "/bin/bash".to_string();
        }
        connection.auth = Some(ConnectionAuth {
            mode: "password".to_string(),
            account_id: Some("password-1".to_string()),
            password_source: Some(ConnectionPasswordSource::Account),
            username_source: Some(ConnectionUsernameSource::Account),
            ..ConnectionAuth::default()
        });
        let prepared = PreparedSessionImport {
            backup: None,
            warnings: Vec::new(),
            custom_icons: Vec::new(),
            groups: base.groups,
            passwords: base.passwords,
            ssh_keys: Vec::new(),
            credentials: Vec::new(),
            connections: vec![connection],
            notices: Vec::new(),
        };

        let catalog = store.import_catalog().expect("catalog");
        let plan = plan_import(&prepared, &catalog);
        let summary = store
            .commit_session_import_with_plan(prepared, plan, Some(catalog.fingerprint()))
            .expect("second import");

        assert_eq!(summary.duplicate_credentials, 1);
        assert_eq!(store.list_passwords().expect("passwords").len(), 1);
        let loaded = store.load_sessions().expect("load sessions");
        let second = loaded
            .connections
            .iter()
            .find(|connection| connection.name == "Second shell")
            .expect("second shell");
        let auth = second.auth.as_ref().expect("auth");
        assert_eq!(auth.account_id.as_deref(), Some(existing_id.as_str()));
        assert_eq!(
            store
                .load_decrypted_password_by_id(&existing_id)
                .expect("account")
                .expect("account record")
                .password
                .expect("password")
                .expose_secret(),
            "secret-value"
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn credential_plan_merges_accounts_and_reports_progress() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-credential-merge");
        let store = ConnectionStore::open(&dir).expect("open store");
        store
            .commit_session_import(prepared_import())
            .expect("first import");
        let existing_id = store.list_passwords().expect("passwords")[0].id.clone();

        let prepared = second_import_with_account();
        let catalog = store.import_catalog().expect("catalog");
        let mut plan = plan_import(&prepared, &catalog);
        plan.set_all(ImportAction::Create);
        let credentials = plan_credentials(&prepared, &catalog);
        assert!(credentials.has_duplicates());

        let mut phases = Vec::new();
        let report = store
            .commit_import_plan(
                prepared,
                plan,
                Some(credentials),
                Some(catalog.fingerprint()),
                &mut |progress| phases.push(progress.phase),
            )
            .expect("commit with credential plan");

        assert_eq!(report.summary.duplicate_credentials, 1);
        assert_eq!(report.summary.imported, 1);
        assert_eq!(store.list_passwords().expect("passwords").len(), 1);
        assert!(report.outcomes.iter().any(|outcome| {
            outcome.target == ImportOutcomeTarget::Account
                && outcome.result
                    == ImportOutcomeResult::Merged {
                        id: existing_id.clone(),
                    }
        }));
        assert_eq!(
            store
                .load_decrypted_password_by_id(&existing_id)
                .unwrap()
                .unwrap()
                .password
                .as_deref(),
            Some("secret-value")
        );
        assert!(phases.contains(&ImportProgressPhase::Sessions));
        assert!(phases.contains(&ImportProgressPhase::Credentials));
        assert_eq!(
            *phases.last().expect("last phase"),
            ImportProgressPhase::Committing
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn skipped_credentials_keep_or_drop_session_references() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-credential-skip");
        let store = ConnectionStore::open(&dir).expect("open store");
        store
            .commit_session_import(prepared_import())
            .expect("first import");
        let existing_id = store.list_passwords().expect("passwords")[0].id.clone();

        // Skip with a stored duplicate: sessions keep pointing at the record.
        let prepared = second_import_with_account();
        let catalog = store.import_catalog().expect("catalog");
        let mut plan = plan_import(&prepared, &catalog);
        plan.set_all(ImportAction::Create);
        let mut credentials = plan_credentials(&prepared, &catalog);
        credentials.set_all(CredentialAction::Skip);
        let report = store
            .commit_import_plan(
                prepared,
                plan,
                Some(credentials),
                Some(catalog.fingerprint()),
                &mut |_| {},
            )
            .expect("commit skipped account");

        assert_eq!(report.summary.skipped_credentials, 1);
        assert_eq!(report.summary.dropped_credentials, 0);
        assert_eq!(store.list_passwords().expect("passwords").len(), 1);
        let loaded = store.load_sessions().expect("load sessions");
        let second = loaded
            .connections
            .iter()
            .find(|connection| connection.name == "Second shell")
            .expect("second shell");
        assert_eq!(
            second.auth.as_ref().expect("auth").account_id.as_deref(),
            Some(existing_id.as_str())
        );

        // Skip without any stored candidate: the session loses the reference.
        let mut prepared = second_import_with_account();
        prepared.passwords[0].name = "Brand new account".to_string();
        prepared.connections[0].name = "Third shell".to_string();
        let catalog = store.import_catalog().expect("catalog");
        let mut plan = plan_import(&prepared, &catalog);
        plan.set_all(ImportAction::Create);
        let mut credentials = plan_credentials(&prepared, &catalog);
        credentials.set_all(CredentialAction::Skip);
        let report = store
            .commit_import_plan(
                prepared,
                plan,
                Some(credentials),
                Some(catalog.fingerprint()),
                &mut |_| {},
            )
            .expect("commit unlinked account");

        assert_eq!(report.summary.dropped_credentials, 1);
        assert_eq!(store.list_passwords().expect("passwords").len(), 1);
        let loaded = store.load_sessions().expect("load sessions");
        let third = loaded
            .connections
            .iter()
            .find(|connection| connection.name == "Third shell")
            .expect("third shell");
        let auth = third.auth.as_ref().expect("auth");
        assert_eq!(auth.account_id, None);
        assert_eq!(auth.password_source, None);
        std::fs::remove_dir_all(dir).ok();
    }

    fn second_import_with_account() -> PreparedSessionImport {
        let mut base = prepared_import();
        let mut connection = base.connections.pop().expect("prepared connection");
        connection.name = "Second shell".to_string();
        connection.auth = Some(ConnectionAuth {
            mode: "password".to_string(),
            account_id: Some("password-1".to_string()),
            password_source: Some(ConnectionPasswordSource::Account),
            username_source: Some(ConnectionUsernameSource::Account),
            ..ConnectionAuth::default()
        });
        PreparedSessionImport {
            backup: None,
            warnings: Vec::new(),
            custom_icons: Vec::new(),
            groups: base.groups,
            passwords: base.passwords,
            ssh_keys: Vec::new(),
            credentials: Vec::new(),
            connections: vec![connection],
            notices: Vec::new(),
        }
    }

    #[test]
    fn replacing_a_target_resolves_its_skipped_proxy_jump() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-proxy-jump");
        let store = ConnectionStore::open(&dir).expect("open store");
        let prepared = PreparedSessionImport {
            backup: None,
            warnings: Vec::new(),
            custom_icons: Vec::new(),
            groups: Vec::new(),
            passwords: Vec::new(),
            ssh_keys: Vec::new(),
            credentials: Vec::new(),
            connections: vec![
                prepared_saved_ssh("source-jump", "Jump", None),
                prepared_saved_ssh("source-target", "Target", Some("source-jump")),
            ],
            notices: Vec::new(),
        };
        store.commit_session_import(prepared).expect("first import");
        let stored = store.list_connections().expect("connections");
        let jump_id = stored
            .iter()
            .find(|connection| connection.name == "Jump")
            .expect("jump")
            .id
            .clone();

        let prepared = PreparedSessionImport {
            backup: None,
            warnings: Vec::new(),
            custom_icons: Vec::new(),
            groups: Vec::new(),
            passwords: Vec::new(),
            ssh_keys: Vec::new(),
            credentials: Vec::new(),
            connections: vec![
                prepared_saved_ssh("source-jump", "Jump", None),
                prepared_saved_ssh("source-target", "Target", Some("source-jump")),
            ],
            notices: Vec::new(),
        };
        let catalog = store.import_catalog().expect("catalog");
        let mut plan = plan_import(&prepared, &catalog);
        plan.entries[0].action = ImportAction::Skip;
        plan.entries[1].action = ImportAction::Replace;

        let summary = store
            .commit_session_import_with_plan(prepared, plan, Some(catalog.fingerprint()))
            .expect("second import");
        assert_eq!(summary.skipped, 1);
        assert_eq!(summary.replaced, 1);
        assert_eq!(summary.proxy_downgraded, 0);

        let connections = store.list_connections().expect("connections");
        assert_eq!(connections.len(), 2);
        let target = connections
            .iter()
            .find(|connection| connection.name == "Target")
            .expect("target");
        assert_eq!(
            target
                .network
                .as_ref()
                .and_then(|network| network.proxy_jump_id.as_deref()),
            Some(jump_id.as_str())
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn changes_between_preparation_and_write_reject_the_entire_plan() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-stale-write");
        let store = ConnectionStore::open(&dir).unwrap();
        let prepared = prepared_import();
        let catalog = store.import_catalog().unwrap();
        let plan = plan_import(&prepared, &catalog);
        let credentials = plan_credentials(&prepared, &catalog);
        let result = store.commit_import_plan(
            prepared,
            plan,
            Some(credentials),
            Some(catalog.fingerprint()),
            &mut |progress| {
                if progress.phase == ImportProgressPhase::Committing {
                    store
                        .commit_session_import(single_connection(prepared_saved_ssh(
                            "other", "Other", None,
                        )))
                        .unwrap();
                }
            },
        );
        assert!(matches!(result, Err(StorageError::StaleImportPlan)));
        assert!(store.list_groups().unwrap().is_empty());
        assert!(store.list_passwords().unwrap().is_empty());
        assert!(store.load_master_key_token().unwrap().is_none());
        let connections = store.list_connections().unwrap();
        assert_eq!(connections.len(), 1);
        assert_eq!(connections[0].name, "Other");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn merged_inline_password_is_kept_without_reencrypting_it() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-inline-merge");
        let store = ConnectionStore::open(&dir).unwrap();
        let mut session = prepared_saved_ssh("remote", "Web", None);
        session.auth = Some(ConnectionAuth {
            mode: "password".into(),
            password: Some("local-inline".to_string().into()),
            // Imported flags are never a reason to skip encryption.
            has_password: true,
            ..ConnectionAuth::default()
        });
        store
            .commit_session_import(single_connection(session.clone()))
            .unwrap();
        let catalog = store.import_catalog().unwrap();
        let id = &catalog.connections[0].id;
        let original = crate::storage::tests::connection_password_record(&store, id);
        assert_ne!(original.password.expose_secret(), "local-inline");
        let login = catalog.connections[0].auth.as_ref().unwrap();
        assert!(login.password.is_none() && login.has_password);
        session.auth.as_mut().unwrap().password = Some("incoming-inline".to_string().into());
        let prepared = single_connection(session);
        let mut plan = plan_import(&prepared, &catalog);
        plan.set_all(ImportAction::Merge);
        let report = store
            .commit_session_import_with_plan(prepared, plan, Some(catalog.fingerprint()))
            .unwrap();
        assert_eq!(report.merged, 1);
        let after = crate::storage::tests::connection_password_record(&store, id);
        assert!(original.password == after.password);
        let opened = store.load_sessions().unwrap().connections.remove(0);
        assert_eq!(
            opened.auth.unwrap().password.as_deref(),
            Some("local-inline")
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn skipped_same_name_account_does_not_link_to_another_user() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-different-user");
        let store = ConnectionStore::open(&dir).unwrap();
        store.commit_session_import(prepared_import()).unwrap();
        let mut incoming = second_import_with_account();
        incoming.passwords[0].username = "another-user".into();
        let catalog = store.import_catalog().unwrap();
        let mut plan = plan_import(&incoming, &catalog);
        plan.set_all(ImportAction::Create);
        let credentials = plan_credentials(&incoming, &catalog);
        let report = store
            .commit_import_plan(incoming, plan, Some(credentials), None, &mut |_| {})
            .unwrap();
        assert_eq!(report.summary.skipped_credentials, 1);
        assert_eq!(report.summary.dropped_credentials, 1);
        let second = store
            .list_connections()
            .unwrap()
            .into_iter()
            .find(|c| c.name == "Second shell")
            .unwrap();
        assert!(second.auth.unwrap().account_id.is_none());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn merging_keys_keeps_the_original_material_and_can_add_a_certificate() {
        use zzclawterm_core::SshKey;
        let dir = crate::storage::tests::unique_temp_dir("session-import-merge-key");
        let store = ConnectionStore::open(&dir).unwrap();
        let mut initial = prepared_import();
        initial.ssh_keys.push(SshKey {
            id: "key-id".into(),
            name: "Shared name".into(),
            sort_order: 0,
            key: Some("original-material".to_owned().into()),
            cert: None,
            passphrase: Some("original-phrase".to_owned().into()),
            key_file_path: None,
            cert_file_path: None,
            has_key_data: false,
            has_cert_data: false,
        });
        store.commit_session_import(initial.clone()).unwrap();
        let original = store.load_ssh_key_by_id("key-id").unwrap().unwrap();
        let catalog = store.import_catalog().unwrap();
        let preview = &catalog.ssh_keys[0];
        assert!(preview.has_key_data && preview.key.is_none() && preview.passphrase.is_none());
        let mut incoming = initial;
        let key = &mut incoming.ssh_keys[0];
        key.key = Some("different-material".to_string().into());
        key.passphrase = Some("other-phrase".to_string().into());
        key.cert = Some("new-certificate".to_string().into());
        let plan = plan_import(&incoming, &catalog);
        let mut credentials = plan_credentials(&incoming, &catalog);
        credentials.set_all(CredentialAction::Merge(Default::default()));
        store
            .commit_import_plan(incoming, plan, Some(credentials), None, &mut |_| {})
            .unwrap();
        let encrypted = store.load_ssh_key_by_id("key-id").unwrap().unwrap();
        assert!(original.key == encrypted.key && original.passphrase == encrypted.passphrase);
        let loaded = store
            .load_decrypted_ssh_key_by_id("key-id")
            .unwrap()
            .unwrap();
        assert_eq!(loaded.key_data.as_deref(), Some("original-material"));
        assert_eq!(loaded.cert_data.as_deref(), Some("new-certificate"));
        assert_eq!(loaded.passphrase.as_deref(), Some("original-phrase"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn forcing_a_new_account_remaps_a_colliding_id_without_overwriting_the_original() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-create-collision");
        let store = ConnectionStore::open(&dir).unwrap();
        store.commit_session_import(prepared_import()).unwrap();
        let mut incoming = second_import_with_account();
        incoming.passwords[0].password = Some("new-password".to_string().into());
        let catalog = store.import_catalog().unwrap();
        let mut plan = plan_import(&incoming, &catalog);
        plan.set_all(ImportAction::Create);
        let mut credentials = plan_credentials(&incoming, &catalog);
        credentials.set_all(CredentialAction::Create);
        store
            .commit_import_plan(incoming, plan, Some(credentials), None, &mut |_| {})
            .unwrap();
        assert_eq!(store.list_passwords().unwrap().len(), 2);
        let second = store
            .list_connections()
            .unwrap()
            .into_iter()
            .find(|c| c.name == "Second shell")
            .unwrap();
        let id = second.auth.unwrap().account_id.unwrap();
        assert_ne!(id, "password-1");
        assert_eq!(
            store
                .load_decrypted_password_by_id(&id)
                .unwrap()
                .unwrap()
                .password
                .as_deref(),
            Some("new-password")
        );
        assert_eq!(
            store
                .load_decrypted_password_by_id("password-1")
                .unwrap()
                .unwrap()
                .password
                .as_deref(),
            Some("secret-value")
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn duplicate_autofills_report_only_the_actual_write_and_keep_the_prompt() {
        let dir = crate::storage::tests::unique_temp_dir("session-import-autofill-result");
        let store = ConnectionStore::open(&dir).unwrap();
        let mut incoming = prepared_import();
        let prompt = SavedCredential {
            id: "autofill".into(),
            name: "web".into(),
            username: "deploy".into(),
            sort_order: 0,
            password: Some("test-password".to_string().into()),
            auth_source: CredentialAuthSource::Direct,
            account_id: None,
            account_ids: vec![],
            enabled: true,
            has_password: false,
            username_prompt_regex: Some("User:".into()),
            password_prompt_regex: Some("Password:".into()),
        };
        incoming.credentials = vec![prompt.clone(), prompt];
        let catalog = store.import_catalog().unwrap();
        let plan = plan_import(&incoming, &catalog);
        let credentials = plan_credentials(&incoming, &catalog);
        let report = store
            .commit_import_plan(incoming, plan, Some(credentials), None, &mut |_| {})
            .unwrap();
        assert_eq!(report.summary.autofill_credentials, 1);
        let results = report
            .outcomes
            .into_iter()
            .filter(|row| row.target == ImportOutcomeTarget::Autofill)
            .collect::<Vec<_>>();
        assert_eq!(results.len(), 2);
        let ImportOutcomeResult::Created { id } = &results[0].result else {
            panic!("first entry was not created")
        };
        assert_eq!(
            results[1].result,
            ImportOutcomeResult::Reused { id: id.clone() }
        );
        let actual = store.load_decrypted_credential_by_id(id).unwrap().unwrap();
        assert_eq!(actual.password.as_deref(), Some("test-password"));
        let (catalog, matches) = store.import_preview_catalog().unwrap();
        assert_eq!(matches, vec![("web".to_string(), "deploy".to_string())]);
        assert_eq!(
            store.import_catalog().unwrap().fingerprint(),
            catalog.fingerprint()
        );
        let entries = store.list_credentials().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].username_prompt_regex.as_deref(), Some("User:"));
        std::fs::remove_dir_all(dir).ok();
    }
}
