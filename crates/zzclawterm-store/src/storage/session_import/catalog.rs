//! Import previews must reflect one snapshot, including updates invisible to the
//! redacted lists (for example, changing a password without changing its name).
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use redb::{ReadableDatabase as _, ReadableTable as _};
use zzclawterm_core::session_import::dedupe::ImportCatalog;
use zzclawterm_core::{SavedConnection, SavedCredential, SavedPassword, SshKey};

use crate::storage::{
    CONNECTION_PASSWORD_PREFIX, CONNECTION_PREFIX, CONNECTIONS_TABLE, CREDENTIAL_PREFIX,
    CREDENTIALS_TABLE, ConnectionStore, GROUP_PREFIX, GROUPS_TABLE, OTP_ACCOUNTS_TABLE, OTP_PREFIX,
    PASSWORD_PREFIX, PROXIES_TABLE, PROXY_PREFIX, SETTINGS_PROXY_GROUPS, SETTINGS_TABLE,
    SSH_KEY_PREFIX, StorageError, deserialize_json, migrate_legacy_ssh_agent_settings,
    sort_connections,
};

impl ConnectionStore {
    pub fn import_catalog(&self) -> Result<ImportCatalog, StorageError> {
        self.load_import_catalog().map(|(catalog, _)| catalog)
    }

    /// Read the UI's duplicate markers from the very same revision as the plan.
    pub fn import_preview_catalog(
        &self,
    ) -> Result<(ImportCatalog, Vec<(String, String)>), StorageError> {
        let (catalog, credentials) = self.load_import_catalog()?;
        let names = credentials
            .into_iter()
            .filter(|credential| credential.auth_source.is_direct())
            .map(|credential| {
                (
                    credential.name.trim().to_lowercase(),
                    credential.username.trim().to_lowercase(),
                )
            })
            .collect();
        Ok((catalog, names))
    }

    pub(super) fn load_import_catalog(
        &self,
    ) -> Result<(ImportCatalog, Vec<SavedCredential>), StorageError> {
        let read = self.db.begin_read()?;
        let mut catalog = ImportCatalog::empty();
        let mut credentials = Vec::new();
        let mut inline = HashSet::new();
        let mut revision = std::collections::hash_map::DefaultHasher::new();
        // Hash stored records (never decrypted data). Neither the snapshot nor the
        // plan carries the encrypted values back to the UI.
        for (definition, prefix) in [
            (GROUPS_TABLE, GROUP_PREFIX),
            (CONNECTIONS_TABLE, ""),
            (OTP_ACCOUNTS_TABLE, OTP_PREFIX),
            (PROXIES_TABLE, PROXY_PREFIX),
            (CREDENTIALS_TABLE, ""),
        ] {
            let table = match read.open_table(definition) {
                Ok(table) => table,
                Err(redb::TableError::TableDoesNotExist(_)) => continue,
                Err(error) => return Err(error.into()),
            };
            for row in table.iter()? {
                let (key, bytes) = row?;
                let key = key.value();
                let bytes = bytes.value();
                if !key.starts_with(prefix) {
                    continue;
                }
                if key.starts_with("connection_custom_icons/")
                    || key.starts_with(OTP_PREFIX)
                    || key.starts_with(PROXY_PREFIX)
                {
                    // Auxiliary records affect a backup import even though their
                    // secrets never travel with the preview catalog.
                    key.hash(&mut revision);
                    bytes.hash(&mut revision);
                    continue;
                }
                if key.starts_with(GROUP_PREFIX) {
                    catalog.groups.push(deserialize_json(bytes)?);
                } else if key.starts_with(CONNECTION_PREFIX) {
                    let mut connection: SavedConnection = deserialize_json(bytes)?;
                    migrate_legacy_ssh_agent_settings(&mut connection);
                    if let Some(auth) = connection.auth.as_mut() {
                        auth.has_password = auth.password.take().is_some();
                    }
                    catalog.connections.push(connection);
                } else if let Some(id) = key.strip_prefix(CONNECTION_PASSWORD_PREFIX) {
                    inline.insert(id.to_string());
                } else if key.starts_with(PASSWORD_PREFIX) {
                    let mut account: SavedPassword = deserialize_json(bytes)?;
                    account.has_password = account.password.take().is_some();
                    catalog.passwords.push(account);
                } else if key.starts_with(SSH_KEY_PREFIX) {
                    let mut key: SshKey = deserialize_json(bytes)?;
                    key.has_key_data = key.key.take().is_some();
                    key.has_cert_data = key.cert.take().is_some();
                    key.passphrase = None;
                    catalog.ssh_keys.push(key);
                } else if key.starts_with(CREDENTIAL_PREFIX) {
                    let mut entry: SavedCredential = deserialize_json(bytes)?;
                    entry.has_password = entry.password.take().is_some();
                    credentials.push(entry);
                } else {
                    continue;
                }
                key.hash(&mut revision);
                bytes.hash(&mut revision);
            }
        }
        match read.open_table(SETTINGS_TABLE) {
            Ok(table) => {
                if let Some(groups) = table.get(SETTINGS_PROXY_GROUPS)? {
                    groups.value().hash(&mut revision);
                }
            }
            Err(redb::TableError::TableDoesNotExist(_)) => {}
            Err(error) => return Err(error.into()),
        }
        catalog.credential_fingerprint = revision.finish();
        for connection in &mut catalog.connections {
            if inline.contains(&connection.id)
                && let Some(auth) = &mut connection.auth
            {
                auth.has_password = true;
            }
        }
        sort_connections(&mut catalog.connections);
        catalog
            .groups
            .sort_by(|a, b| (a.sort_order, &a.name, &a.id).cmp(&(b.sort_order, &b.name, &b.id)));
        catalog
            .passwords
            .sort_by(|a, b| (a.sort_order, &a.name, &a.id).cmp(&(b.sort_order, &b.name, &b.id)));
        catalog
            .ssh_keys
            .sort_by(|a, b| (a.sort_order, &a.name, &a.id).cmp(&(b.sort_order, &b.name, &b.id)));
        Ok((catalog, credentials))
    }
}
