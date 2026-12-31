use gpui::{Context, Window};
use rust_i18n::t;
use zzclawterm_connections_gpui::models::ConnectionKindTab;
use zzclawterm_core::SavedConnection;
use zzclawterm_core::action_links::ActionLinkNetworkTool;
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
    if item.kind == ActionLinkKind::Ip
        && let Ok(address) = item.value.parse::<std::net::Ipv4Addr>()
    {
        let tools = [
            ActionLinkNetworkTool::Ping,
            ActionLinkNetworkTool::HostScan,
            ActionLinkNetworkTool::PortScan,
        ]
        .map(|tool| network_tool_action(tool, address));
        let connections = [
            ConnectionBatchKind::Ssh,
            ConnectionBatchKind::Telnet,
            ConnectionBatchKind::Ftp,
            ConnectionBatchKind::Rdp,
            ConnectionBatchKind::Vnc,
            ConnectionBatchKind::Spice,
            ConnectionBatchKind::Browser,
        ]
        .into_iter()
        .filter_map(|kind| {
            let protocol = ConnectionKindTab::from_batch_kind(kind).persistence_id();
            connection_action(
                catalog,
                &item.value,
                kind.default_port(),
                Some(kind),
                &format!("conn-{protocol}"),
            )
        });
        actions.splice(0..0, tools.into_iter().chain(connections));
        return;
    }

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
            "conn",
        )
    {
        actions.insert(0, action);
    }
}

fn network_tool_action(
    tool: ActionLinkNetworkTool,
    address: std::net::Ipv4Addr,
) -> ActionLinkAction {
    let target = tool.target(address);
    let (id, label) = match tool {
        ActionLinkNetworkTool::Ping => (
            "net-ping",
            t!("terminal.actionLinkPing", target = target.as_str()),
        ),
        ActionLinkNetworkTool::HostScan => (
            "net-host-scan",
            t!("terminal.actionLinkHostScan", target = target.as_str()),
        ),
        ActionLinkNetworkTool::PortScan => (
            "net-port-scan",
            t!("terminal.actionLinkPortScan", target = target.as_str()),
        ),
    };
    ActionLinkAction {
        id: id.into(),
        label: label.to_string(),
        target: ActionLinkTarget::OpenNetworkTool { tool, target },
        mac_format: None,
        mac_case: None,
        is_default: false,
    }
}

fn connection_action(
    catalog: &[SavedConnection],
    host: &str,
    port: u16,
    hint: Option<ConnectionBatchKind>,
    id_prefix: &str,
) -> Option<ActionLinkAction> {
    let saved = matching_connection(catalog, host, port, hint);
    let kind = saved
        .map(|entry| ConnectionBatchKind::from_config(&entry.config))
        .or(hint)?;
    let (id, label) = match saved {
        Some(entry) => (
            "open",
            t!(
                "terminal.actionLinkOpenExistingConnection",
                name = zzclawterm_core::truncate_preview(&entry.name, 16)
            ),
        ),
        None => (
            "new",
            t!(
                "terminal.actionLinkNewConnection",
                kind = ConnectionKindTab::from_batch_kind(kind).label()
            ),
        ),
    };
    Some(ActionLinkAction {
        id: format!("{id_prefix}-{id}"),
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

    #[test]
    fn ipv4_menu_offers_network_drafts_and_each_default_protocol_once() {
        let actions = menu("192.0.2.5", &[ssh(22)]);
        let ids = actions.iter().map(|a| a.id.as_str()).collect::<Vec<_>>();
        assert_eq!(
            ids,
            [
                "net-ping",
                "net-host-scan",
                "net-port-scan",
                "conn-ssh-open",
                "conn-telnet-new",
                "conn-ftp-new",
                "conn-rdp-new",
                "conn-vnc-new",
                "conn-spice-new",
                "conn-browser-new",
                "ping",
                "traceroute",
                "ssh",
                "curl-http",
            ]
        );
        assert_eq!(actions[0].target.text(), "192.0.2.0/24");
        assert_eq!(actions[1].target.text(), "192.0.2.0/24");
        assert_eq!(actions[2].target.text(), "192.0.2.5");
        for action in &actions[3..10] {
            let ActionLinkTarget::OpenConnection {
                kind,
                host,
                port,
                saved_id,
            } = &action.target
            else {
                panic!("expected a connection action")
            };
            assert_eq!(host, "192.0.2.5");
            assert_eq!(*port, kind.default_port());
            assert_eq!(saved_id.is_some(), *kind == ConnectionBatchKind::Ssh);
        }
        let mut defaults = actions.iter().filter(|a| a.is_default);
        assert_eq!(defaults.next().unwrap().id, "ping");
        assert!(defaults.next().is_none());
    }

    #[gpui::test]
    fn one_address_group_stays_open_and_reclicking_it_closes_the_panel(
        cx: &mut gpui::TestAppContext,
    ) {
        use super::super::mac_tests::{MenuHost, draw};
        use crate::features::test_support::app_with_visible_local_session;
        use crate::models::{ActionLinkMenuAction, ActionLinkMenuState};
        use crate::test_support::{TestAppCleanup, TestConfigDir};
        use gpui::{AppContext as _, Modifiers, px};
        use zzclawterm_ui::zzclaw_root;

        let root = TestConfigDir::new("zzclawterm-address-menu");
        let _cleanup = TestAppCleanup::new(cx);
        let app = app_with_visible_local_session(cx, root.path(), "source");
        app.update(cx, |app, cx| {
            app.sync_component_theme(cx);
            app.terminal.menus.action_link_menu = Some(ActionLinkMenuState {
                expanded: None,
                generation: 1,
                session_id: "source".into(),
                x: px(900.),
                y: px(700.),
                kind_label: "IPv4".into(),
                value: "192.0.2.5".into(),
                actions: menu("192.0.2.5", &[])
                    .into_iter()
                    .map(|a| ActionLinkMenuAction {
                        id: a.id,
                        label: a.label,
                        target: a.target,
                        mac_format: None,
                        mac_case: None,
                        is_default: a.is_default,
                    })
                    .collect(),
            });
        });
        let (_, cx) = cx.add_window_view(move |window, cx| {
            cx.observe(&app, |_, _, cx| cx.notify()).detach();
            let host = cx.new(|_| MenuHost { app });
            zzclaw_root(host, window, cx)
        });
        draw(cx);
        let tools = cx.debug_bounds("action-link-menu-group-network").unwrap();
        let connections = cx
            .debug_bounds("action-link-menu-group-connections")
            .unwrap();
        assert!(cx.debug_bounds("action-link-submenu").is_none());
        cx.simulate_click(tools.center(), Modifiers::default());
        draw(cx);
        let first = cx.debug_bounds("action-link-submenu").unwrap();
        cx.simulate_click(connections.center(), Modifiers::default());
        draw(cx);
        let second = cx.debug_bounds("action-link-submenu").unwrap();
        assert!(second.size.height > first.size.height);
        let viewport = cx.update(|window, _| window.viewport_size());
        assert!(second.right() <= viewport.width - px(8.));
        assert!(second.bottom() <= viewport.height - px(8.));
        cx.simulate_click(connections.center(), Modifiers::default());
        draw(cx);
        assert!(cx.debug_bounds("action-link-submenu").is_none());
    }
}
