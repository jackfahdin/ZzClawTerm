use redb::{ReadableTable as _, WriteTransaction};
use serde::{Serialize, de::DeserializeOwned};
use zzclawterm_core::SavedConnection;

use super::resolution::ImportRecord;
use crate::storage::{
    CONNECTION_PASSWORD_PREFIX, CREDENTIALS_TABLE, ConnectionPasswordRecord, StorageError,
    deserialize_json, entity_key, write_json_in_txn,
};

/// The catalog deliberately holds no ciphertext. Restore it only after the
/// incoming fields have been encrypted, under the same lock as the final write.
pub(super) fn write_record<T: ImportRecord + Serialize + DeserializeOwned>(
    txn: &WriteTransaction,
    prefix: &str,
    incoming: &T,
    merge: bool,
) -> Result<(), StorageError> {
    let key = entity_key(prefix, incoming.id());
    let previous: Option<serde_json::Value> = {
        let table = txn.open_table(CREDENTIALS_TABLE)?;
        table
            .get(key.as_str())?
            .map(|raw| deserialize_json(raw.value()))
            .transpose()?
    };
    let Some(mut raw) = previous else {
        if merge {
            return Err(StorageError::StaleImportPlan);
        }
        return write_json_in_txn(txn, CREDENTIALS_TABLE, &key, incoming);
    };
    let stored: T = serde_json::from_value(raw.clone())?;
    let updated = if merge {
        stored.merge(incoming)
    } else {
        stored.replace(incoming)
    };
    // Preserve future fields, but allow known optional properties (e.g.
    // an empty account username) to disappear on an explicit replacement.
    if let Some(fields) = serde_json::to_value(&stored)?.as_object() {
        for field in fields.keys() {
            raw.as_object_mut()
                .ok_or_else(|| StorageError::InvalidData("invalid credential record".into()))?
                .remove(field);
        }
    }
    let mut output = serde_json::to_value(updated)?;
    crate::storage::merge_unknown_json(&raw, &mut output);
    write_json_in_txn(txn, CREDENTIALS_TABLE, &key, &output)
}

pub(super) fn restore_inline_password(
    txn: &WriteTransaction,
    connection: &mut SavedConnection,
) -> Result<(), StorageError> {
    let Some(auth) = connection.auth.as_mut() else {
        return Ok(());
    };
    if !auth.has_password || auth.password.is_some() {
        return Ok(());
    }
    let table = txn.open_table(CREDENTIALS_TABLE)?;
    let key = entity_key(CONNECTION_PASSWORD_PREFIX, &connection.id);
    let raw = table
        .get(key.as_str())?
        .ok_or(StorageError::StaleImportPlan)?;
    let record: ConnectionPasswordRecord = deserialize_json(raw.value())?;
    auth.password = Some(record.password);
    Ok(())
}
