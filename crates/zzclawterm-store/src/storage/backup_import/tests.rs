use std::path::{Path, PathBuf};

use serde_json::json;
use zzclawterm_core::session_import::credential_plan::{CredentialAction, plan_credentials};
use zzclawterm_core::session_import::dedupe::{ImportAction, ImportPlan, plan_import};
use zzclawterm_core::{
    ConnectionAuth, ConnectionNetwork, ConnectionPostLogin, CredentialAuthSource, Group,
    PostLoginCandidate, PostLoginSend, PostLoginStep, PreparedSessionImport, ProxyConfig,
    ProxyGroup, RawPortableSnapshot, SavedConnection, SavedPassword, SessionsConfig,
};

use super::{BackupImportError, prepare_backup_import};
use crate::{
    ConnectionStore, StorageError, decode_encrypted_raw_portable_snapshot,
    encode_encrypted_raw_portable_snapshot,
};

const PASSWORD: &str = "snapshot-fixture";

fn account(name: &str, password: &str) -> SavedPassword {
    SavedPassword {
        id: "account".into(),
        sort_order: 0,
        username: "deploy".into(),
        name: name.into(),
        password: Some(password.into()),
        has_password: false,
    }
}

fn connection(id: &str) -> SavedConnection {
    serde_json::from_value(json!({
        "type":"ssh", "name":id, "id":id, "host":format!("{id}.example"),
        "port":22, "username":"deploy", "future":{"enabled":true}
    }))
    .unwrap()
}

fn backup(dir: &Path) -> PathBuf {
    let source = ConnectionStore::open(dir.join("source")).unwrap();
    source
        .save_password(account("imported", "account value"))
        .unwrap();
    source.save_ssh_key(serde_json::from_value(json!({
        "id":"key","name":"fixture","key":"key value","cert":"cert value","passphrase": "   "
    })).unwrap()).unwrap();
    source
        .save_otp_entry(
            serde_json::from_value(json!({
                "id":"otp","issuer":"test","username":"deploy","secret":"otp value"
            }))
            .unwrap(),
        )
        .unwrap();
    source.save_credential(serde_json::from_value(json!({
        "id":"cred","name":"login","username":"","auth_source":"account","account_id":"account"
    })).unwrap()).unwrap();
    source
        .replace_proxy_groups(&[ProxyGroup {
            id: "gateways".into(),
            name: "Gateways".into(),
            sort_order: 0,
        }])
        .unwrap();
    source
        .replace_proxies(&[ProxyConfig {
            id: "proxy".into(),
            name: "imported proxy".into(),
            group_id: Some("gateways".into()),
            password: Some("proxy value".into()),
            password_id: Some("account".into()),
            ..Default::default()
        }])
        .unwrap();
    let mut target = connection("box");
    target.group_id = Some("child".into());
    target.auth = Some(ConnectionAuth {
        mode: "password".into(),
        account_id: Some("account".into()),
        key_id: Some("key".into()),
        otp_id: Some("otp".into()),
        ..Default::default()
    });
    target.network = Some(ConnectionNetwork {
        proxy_id: Some("proxy".into()),
        ..Default::default()
    });
    target.post_login = Some(ConnectionPostLogin {
        interactive_enabled: true,
        steps: vec![PostLoginStep {
            candidates: vec![
                PostLoginCandidate {
                    send: PostLoginSend::Password {
                        credential_id: "cred".into(),
                        account_id: Some("account".into()),
                    },
                    ..Default::default()
                },
                PostLoginCandidate {
                    send: PostLoginSend::Otp {
                        otp_id: "otp".into(),
                    },
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    });
    let mut other = connection("other");
    other.auth = Some(ConnectionAuth {
        mode: "password".into(),
        password: Some("inline value".into()),
        ..Default::default()
    });
    source
        .replace_sessions(&SessionsConfig {
            groups: vec![
                Group {
                    id: "root".into(),
                    name: "Work".into(),
                    ..Default::default()
                },
                Group {
                    id: "child".into(),
                    name: "Prod".into(),
                    parent_id: Some("root".into()),
                    ..Default::default()
                },
            ],
            connections: vec![target, other],
            custom_icons: vec![],
        })
        .unwrap();
    let path = dir.join("backup.zz");
    source
        .export_encrypted_portable_snapshot_from_open_store(&path, "test", "2.2.0", PASSWORD)
        .unwrap();
    path
}

fn read(path: &Path) -> PreparedSessionImport {
    prepare_backup_import(path, PASSWORD.into(), || false).unwrap()
}

fn write(path: &Path, mut snapshot: RawPortableSnapshot) {
    snapshot.recalculate_hash().unwrap();
    std::fs::write(
        path,
        encode_encrypted_raw_portable_snapshot(&snapshot, PASSWORD).unwrap(),
    )
    .unwrap();
}

#[test]
fn a_backup_reopens_with_local_secrets_and_remapped_dependencies() {
    let dir = tempfile::tempdir().unwrap();
    let path = backup(dir.path());
    let prepared = prepare_backup_import(&path, format!(" {PASSWORD} ").into(), || false).unwrap();
    assert!(
        prepared
            .groups
            .contains(&vec!["Work".into(), "Prod".into()])
    );
    let debug = format!("{prepared:?}");
    assert!(!debug.contains("value") && !debug.contains("phrase"));
    let dest = dir.path().join("target");
    let target = ConnectionStore::open(&dest).unwrap();
    target
        .save_password(account("local", "local value"))
        .unwrap();
    target
        .replace_proxies(&[ProxyConfig {
            id: "proxy".into(),
            name: "local".into(),
            ..Default::default()
        }])
        .unwrap();
    target
        .replace_proxy_groups(&[ProxyGroup {
            id: "gateways".into(),
            name: "local".into(),
            sort_order: 0,
        }])
        .unwrap();
    target
        .save_otp_entry(
            serde_json::from_value(json!({
                "id":"otp","issuer":"local","secret":"local seed"
            }))
            .unwrap(),
        )
        .unwrap();
    let catalog = target.import_catalog().unwrap();
    let mut credentials = plan_credentials(&prepared, &catalog);
    credentials.set_all(CredentialAction::Create);
    let plan = plan_import(&prepared, &catalog);
    let report = target
        .commit_import_plan(
            prepared,
            plan,
            Some(credentials),
            Some(catalog.fingerprint()),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(report.summary.imported, 2);
    drop(target);
    let target = ConnectionStore::open(&dest).unwrap();
    let sessions = target.load_sessions().unwrap();
    let imported = sessions
        .connections
        .iter()
        .find(|entry| entry.name == "box")
        .unwrap();
    assert_eq!(
        serde_json::to_value(imported).unwrap()["future"]["enabled"],
        true
    );
    let other = sessions
        .connections
        .iter()
        .find(|entry| entry.name == "other")
        .unwrap();
    assert_eq!(
        other.auth.as_ref().unwrap().password.as_deref(),
        Some("inline value")
    );
    let auth = imported.auth.as_ref().unwrap();
    let account_id = auth.account_id.as_deref().unwrap();
    assert_ne!(account_id, "account");
    assert_eq!(
        target
            .load_decrypted_password_by_id(account_id)
            .unwrap()
            .unwrap()
            .password
            .as_deref(),
        Some("account value")
    );
    assert_eq!(
        target
            .load_decrypted_password_by_id("account")
            .unwrap()
            .unwrap()
            .password
            .as_deref(),
        Some("local value")
    );
    let key = target
        .load_decrypted_ssh_key_by_id(auth.key_id.as_deref().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(key.key_data.as_deref(), Some("key value"));
    assert_eq!(key.cert_data.as_deref(), Some("cert value"));
    assert_eq!(key.passphrase.as_deref(), Some("   "));
    let otp = auth.otp_id.as_deref().unwrap();
    assert_ne!(otp, "otp");
    assert_eq!(
        target
            .load_decrypted_otp_entry_by_id(otp)
            .unwrap()
            .unwrap()
            .secret
            .as_deref(),
        Some("otp value")
    );
    let proxies = target.list_proxies().unwrap();
    assert_eq!(proxies.len(), 2);
    let proxy = proxies.iter().find(|p| p.name == "imported proxy").unwrap();
    assert_eq!(
        imported.network.as_ref().unwrap().proxy_id.as_ref(),
        Some(&proxy.id)
    );
    assert_eq!(proxy.password_id.as_deref(), Some(account_id));
    assert_eq!(proxy.password.as_deref(), Some("proxy value"));
    assert_eq!(target.list_proxy_groups().unwrap().len(), 2);
    assert_ne!(proxy.group_id.as_deref(), Some("gateways"));
    let credential = target.list_credentials().unwrap().pop().unwrap();
    assert_eq!(credential.auth_source, CredentialAuthSource::Account);
    assert_eq!(credential.account_id.as_deref(), Some(account_id));
    let candidates = &imported.post_login.as_ref().unwrap().steps[0].candidates;
    assert_eq!(
        candidates[0].send,
        PostLoginSend::Password {
            credential_id: credential.id,
            account_id: Some(account_id.into())
        }
    );
    assert_eq!(
        candidates[1].send,
        PostLoginSend::Otp { otp_id: otp.into() }
    );
}

#[test]
fn skipping_connections_and_accounts_does_not_copy_their_secrets_or_dependencies() {
    let dir = tempfile::tempdir().unwrap();
    let prepared = read(&backup(dir.path()));
    let target = ConnectionStore::open(dir.path().join("target")).unwrap();
    let catalog = target.import_catalog().unwrap();
    let mut credentials = plan_credentials(&prepared, &catalog);
    credentials.set_all(CredentialAction::Skip);
    let mut plan = plan_import(&prepared, &catalog);
    for entry in &mut plan.entries {
        entry.action = ImportAction::Skip;
    }
    let report = target
        .commit_import_plan(prepared, plan, Some(credentials), None, &mut |_| {})
        .unwrap();
    assert_eq!(report.summary.skipped, 2);
    assert!(target.list_groups().unwrap().is_empty());
    assert!(target.list_connections().unwrap().is_empty());
    assert!(target.list_otp_entries().unwrap().is_empty());
    assert!(target.list_proxies().unwrap().is_empty());
    assert!(target.list_proxy_groups().unwrap().is_empty());
    assert!(target.list_passwords().unwrap().is_empty());
    assert!(target.list_ssh_keys().unwrap().is_empty());
    assert!(target.list_credentials().unwrap().is_empty());
    assert!(target.load_master_key_token().unwrap().is_none());
}

#[test]
fn changed_auxiliary_data_rejects_the_entire_import() {
    let dir = tempfile::tempdir().unwrap();
    let prepared = read(&backup(dir.path()));
    let target = ConnectionStore::open(dir.path().join("target")).unwrap();
    let before = target.import_catalog().unwrap().fingerprint();
    target
        .replace_proxy_groups(&[ProxyGroup {
            id: "new".into(),
            name: "local".into(),
            sort_order: 0,
        }])
        .unwrap();
    let plan = ImportPlan::import_all(prepared.connections.len());
    let result = target.commit_session_import_with_plan(prepared, plan, Some(before));
    assert!(matches!(result, Err(StorageError::StaleImportPlan)));
    assert!(target.list_credentials().unwrap().is_empty());
    assert!(target.list_connections().unwrap().is_empty());
    assert!(target.load_master_key_token().unwrap().is_none());
    assert_eq!(target.list_proxy_groups().unwrap().len(), 1);
}

#[test]
fn wrong_password_cancelled_read_and_damaged_records_cannot_produce_an_import() {
    let dir = tempfile::tempdir().unwrap();
    let path = backup(dir.path());
    for password in ["", "   ", "wrong"] {
        assert!(matches!(
            prepare_backup_import(&path, password.into(), || false),
            Err(BackupImportError::PasswordRejected)
        ));
    }
    assert!(matches!(
        prepare_backup_import(&path, PASSWORD.into(), || true),
        Err(BackupImportError::Read)
    ));
    let bytes = std::fs::read(&path).unwrap();
    let mut snapshot = decode_encrypted_raw_portable_snapshot(&bytes, PASSWORD).unwrap();
    snapshot
        .entities
        .insert("passwords".into(), json!({"passwords":[]}).to_string());
    write(&path, snapshot.clone());
    assert!(matches!(
        prepare_backup_import(&path, PASSWORD.into(), || false),
        Err(BackupImportError::MissingReference)
    ));
    snapshot.entities.insert(
        "passwords".into(),
        json!({"passwords":[{"id":"account","name":"account","password":"corrupt payload"}]})
            .to_string(),
    );
    write(&path, snapshot);
    assert!(matches!(
        prepare_backup_import(&path, PASSWORD.into(), || false),
        Err(BackupImportError::InvalidBackup)
    ));
    std::fs::write(&path, b"not a snapshot").unwrap();
    assert!(prepare_backup_import(&path, PASSWORD.into(), || false).is_err());
}

#[test]
fn legacy_backup_without_a_vault_or_optional_fields_preserves_plaintext() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy.zz");
    let mut snapshot = RawPortableSnapshot::backup("old", "1.9.0");
    snapshot.entities.insert(
        "sessions".into(),
        json!({"sessions":[connection("legacy")]}).to_string(),
    );
    snapshot.entities.insert(
        "passwords".into(),
        json!({"passwords":[{"id":"account","name":"fixture","password":" legacy "}]}).to_string(),
    );
    write(&path, snapshot);
    let prepared = read(&path);
    assert_eq!(prepared.connections[0].name, "legacy");
    assert_eq!(prepared.passwords[0].password.as_deref(), Some(" legacy "));
    let records = prepared.backup.unwrap();
    assert!(
        records.otp_entries.is_empty()
            && records.proxies.is_empty()
            && records.proxy_groups.is_empty()
    );
}

#[test]
fn a_late_icon_conflict_rolls_back_the_entire_write() {
    use zzclawterm_core::ConnectionCustomIcon;

    let dir = tempfile::tempdir().unwrap();
    let mut prepared = read(&backup(dir.path()));
    let target = ConnectionStore::open(dir.path().join("target")).unwrap();
    let mut icon = ConnectionCustomIcon {
        id: "custom-icon-id".into(),
        name: "local".into(),
        data_url: "data:image/png;base64,AAAA".into(),
        created_at_ms: 0,
        updated_at_ms: 0,
    };
    target.save_connection_custom_icon(&icon).unwrap();
    prepared.connections[0].icon = Some(icon.id.clone());
    icon.data_url = "data:image/png;base64,BBBB".into();
    prepared.custom_icons.push(icon);
    let before = target.import_catalog().unwrap().fingerprint();
    assert!(matches!(
        target.commit_session_import(prepared),
        Err(StorageError::InvalidData(_))
    ));
    assert_eq!(target.import_catalog().unwrap().fingerprint(), before);
    assert!(target.load_master_key_token().unwrap().is_none());
    assert_eq!(
        target.list_connection_custom_icons().unwrap()[0].data_url,
        "data:image/png;base64,AAAA"
    );
}

#[test]
fn deselecting_a_linked_account_disables_its_interactive_login_step() {
    let dir = tempfile::tempdir().unwrap();
    let prepared = read(&backup(dir.path()));
    let target = ConnectionStore::open(dir.path().join("target")).unwrap();
    let catalog = target.import_catalog().unwrap();
    let mut credentials = plan_credentials(&prepared, &catalog);
    credentials.entries[0].action = CredentialAction::Skip;
    let plan = plan_import(&prepared, &catalog);
    let report = target
        .commit_import_plan(prepared, plan, Some(credentials), None, &mut |_| {})
        .unwrap();
    assert!(report.summary.dropped_credentials > 0);
    assert!(target.list_credentials().unwrap().is_empty());
    assert!(target.list_passwords().unwrap().is_empty());
    let sessions = target.load_sessions().unwrap();
    let imported = sessions
        .connections
        .iter()
        .find(|entry| entry.name == "box")
        .unwrap();
    let login = imported.post_login.as_ref().unwrap();
    assert!(!login.interactive_enabled);
    assert_eq!(login.steps[0].candidates.len(), 1);
    assert_eq!(target.list_proxies().unwrap()[0].password_id, None);
}

#[test]
fn a_group_credential_keeps_only_selected_accounts_and_prompt_references() {
    let dir = tempfile::tempdir().unwrap();
    let mut prepared = read(&backup(dir.path()));
    let mut secondary = account("disallowed", "not selected");
    secondary.id = "secondary".into();
    prepared.passwords.push(secondary);
    let credential = &mut prepared.credentials[0];
    credential.auth_source = CredentialAuthSource::AccountGroup;
    credential.account_id = None;
    credential.account_ids = vec!["secondary".into(), "account".into()];
    let target = ConnectionStore::open(dir.path().join("target")).unwrap();
    let catalog = target.import_catalog().unwrap();
    let mut decisions = plan_credentials(&prepared, &catalog);
    decisions.entries[1].action = CredentialAction::Skip;
    let plan = plan_import(&prepared, &catalog);
    target
        .commit_import_plan(prepared, plan, Some(decisions), None, &mut |_| {})
        .unwrap();
    let credential = target.list_credentials().unwrap().pop().unwrap();
    assert_eq!(credential.auth_source, CredentialAuthSource::Account);
    assert_eq!(credential.account_id.as_deref(), Some("account"));
    assert!(credential.account_ids.is_empty());
    assert!(target.load_password_by_id("secondary").unwrap().is_none());
    let sessions = target.load_sessions().unwrap();
    let imported = sessions
        .connections
        .iter()
        .find(|entry| entry.name == "box")
        .unwrap();
    let login = imported.post_login.as_ref().unwrap();
    assert!(login.interactive_enabled);
    assert_eq!(
        login.steps[0].candidates[0].send,
        PostLoginSend::Password {
            credential_id: credential.id,
            account_id: Some("account".into())
        }
    );
}
