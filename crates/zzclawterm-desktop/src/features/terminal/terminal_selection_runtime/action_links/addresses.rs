use gpui::{Context, Window};
use rust_i18n::t;
use zzclawterm_connections_gpui::models::ConnectionKindTab;
use zzclawterm_core::SavedConnection;
use zzclawterm_core::action_links::connection::matching_connection;
use zzclawterm_core::models::connection_batch::ConnectionBatchKind;
use zzclawterm_core::models::host_scan::connection_kind_for_host_scan_port;

use crate::action_links::{ActionLinkAction, ActionLinkKind, ActionLinkMatch, ActionLinkTarget};
use crate::features::ZzClawTermApp;
use crate::models::ConnectionEditorSeed;

pub(super) fn add_menu_actions(
    item: &ActionLinkMatch,
    catalog: &[SavedConnection],
    actions: &mut Vec<ActionLinkAction>,
) {
    if item.kind == ActionLinkKind::HostPort
        && let Some(host) = item.host.as_deref()
        && let Some(port) = item
            .port
            .as_deref()
            .and_then(|value| value.parse::<u16>().ok())
        && let Some(action) = connection_action(
            catalog,
            host,
            port,
            connection_kind_for_host_scan_port(port),
        )
    {
        actions.insert(0, action);
    }
}

fn connection_action(
    catalog: &[SavedConnection],
    host: &str,
    port: u16,
    hint: Option<ConnectionBatchKind>,
) -> Option<ActionLinkAction> {
    let saved = matching_connection(catalog, host, port, hint);
    let kind = saved
        .map(|entry| ConnectionBatchKind::from_config(&entry.config))
        .or(hint)?;
    let (id, label) = match saved {
        Some(entry) => (
            "conn-open",
            t!(
                "terminal.actionLinkOpenExistingConnection",
                name = zzclawterm_core::truncate_preview(&entry.name, 16)
            ),
        ),
        None => (
            "conn-new",
            t!(
                "terminal.actionLinkNewConnection",
                kind = ConnectionKindTab::from_batch_kind(kind).label()
            ),
        ),
    };
    Some(ActionLinkAction {
        id: id.into(),
        label: label.to_string(),
        target: ActionLinkTarget::OpenConnection {
            kind,
            host: host.to_owned(),
            port,
            saved_id: saved.map(|entry| entry.id.clone()),
        },
        mac_format: None,
        mac_case: None,
        is_default: false,
    })
}

impl ZzClawTermApp {
    pub(super) fn open_address_connection(
        &mut self,
        kind: ConnectionBatchKind,
        host: &str,
        port: u16,
        saved_id: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A catalog reload between rendering and clicking must never silently
        // switch to another account, even if both use the same endpoint.
        if let Some(saved_id) = saved_id
            && let Some(entry) =
                matching_connection(self.connection_state.connections(), host, port, Some(kind))
            && entry.id == saved_id
            && ConnectionBatchKind::from_config(&entry.config) == kind
        {
            self.start_saved_connection(entry.clone(), window, cx);
            return;
        }
        self.open_connection_editor_prefilled(
            ConnectionEditorSeed::from_endpoint(
                ConnectionKindTab::from_batch_kind(kind),
                host,
                port,
                None,
            ),
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::add_menu_actions;
    use crate::action_links::{
        ActionLinkAction, ActionLinkPlatform, ActionLinkTarget, actions_for_match_on,
    };
    use zzclawterm_core::action_links::find_action_links;
    use zzclawterm_core::models::connection_batch::ConnectionBatchKind;
    use zzclawterm_core::{ActionLinksMatcherSettings, SavedConnection};

    fn menu(text: &str, catalog: &[SavedConnection]) -> Vec<ActionLinkAction> {
        crate::preload_i18n().unwrap();
        let item = find_action_links(text, &ActionLinksMatcherSettings::default(), true).remove(0);
        let mut actions = actions_for_match_on(&item, ActionLinkPlatform::Posix);
        add_menu_actions(&item, catalog, &mut actions);
        actions
    }

    fn ssh(port: u16) -> SavedConnection {
        serde_json::from_value(serde_json::json!({
            "id": "dev",
            "name": "Lab",
            "type": "ssh",
            "host": "192.0.2.5",
            "port": port,
            "username": "user",
        }))
        .unwrap()
    }

    #[test]
    fn host_port_preserves_the_modifier_command_and_prefers_the_saved_endpoint() {
        let actions = menu("192.0.2.5:23", &[]);
        assert!(matches!(
            &actions[0].target,
            ActionLinkTarget::OpenConnection {
                kind: ConnectionBatchKind::Telnet,
                port: 23,
                saved_id: None,
                ..
            }
        ));
        assert_eq!(
            actions
                .iter()
                .filter(|action| action.is_default)
                .map(|action| action.id.as_str())
                .collect::<Vec<_>>(),
            ["curl-http"]
        );
        for port in [23, 2222] {
            let actions = menu(&format!("192.0.2.5:{port}"), &[ssh(port)]);
            assert!(matches!(
                &actions[0].target, ActionLinkTarget::OpenConnection {
                    kind: ConnectionBatchKind::Ssh, saved_id: Some(id), ..
                } if id == "dev"
            ));
            assert!(actions[0].label.contains("Lab"));
            assert!(!actions[0].is_default);
        }
        assert!(
            menu("192.0.2.5:2222", &[ssh(22)])
                .iter()
                .all(|action| !matches!(action.target, ActionLinkTarget::OpenConnection { .. }))
        );
    }
}
