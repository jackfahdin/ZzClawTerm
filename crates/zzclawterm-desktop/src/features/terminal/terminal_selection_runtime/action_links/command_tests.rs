use std::{io::Read, net::TcpListener, time::Duration};

use gpui::{TestAppContext, px};
use zzclawterm_core::terminal::editing::EditPhase;
use zzclawterm_transport::TelnetSessionConfig;

use crate::action_links::ActionLinkTarget;
use crate::features::test_support::{app_with_visible_local_session, session_focus_test_window};
use crate::models::{ActionLinkMenuAction, ActionLinkMenuState, SessionLaunchConfig};
use crate::test_support::TestConfigDir;

#[gpui::test]
fn action_link_command_dispatch_and_menu_follow_current_insert_setting(cx: &mut TestAppContext) {
    let root = TestConfigDir::new("zzclawterm-action-link-command-wire");
    let app = app_with_visible_local_session(cx, root.path(), "fixture");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let (manager, id, peer) = app.update(cx, |app, _| {
        let manager = app.session.manager_handle();
        let config = TelnetSessionConfig {
            host: "127.0.0.1".into(),
            port: listener.local_addr().unwrap().port(),
            raw_tcp: true,
            ..Default::default()
        };
        app.sync_input.create_group();
        let [id, peer] = std::array::from_fn(|_| {
            let info = manager.create_telnet_session(config.clone()).unwrap();
            let mut metadata = app.session.metadata("fixture").unwrap().clone();
            metadata.launch_config = SessionLaunchConfig::Telnet(config.clone());
            app.session.register_session_metadata(&info.id, metadata);
            app.terminal
                .seed_session_view(info.id.clone(), String::new(), "UTF-8");
            app.sync_input.toggle_selected_session(info.id.clone());
            info.id
        });
        app.session.select_active_session(&id);
        app.terminal.editing.activate(&id);
        assert_eq!(app.sync_peer_session_ids(&id), vec![peer.clone()]);
        (manager, id, peer)
    });
    let mut stream = listener.accept().unwrap().0;
    let mut peer_stream = listener.accept().unwrap().0;
    peer_stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let cx = session_focus_test_window(cx, &app);
    // Return to execution after insertion to catch cached preference values.
    for insert in [false, true, false] {
        for via_menu in [false, true] {
            cx.update(|window, cx| {
                app.update(cx, |app, cx| {
                    let target = ActionLinkTarget::ExecuteCommand("echo action-link\r\n".into());
                    let state = app.terminal.editing.state_mut();
                    state.model.clear_input();
                    state.model.phase = EditPhase::Ready;
                    let menu = ActionLinkMenuState {
                        expanded: None,
                        generation: 1,
                        session_id: id.clone(),
                        x: px(0.),
                        y: px(0.),
                        kind_label: "command".into(),
                        value: "fixture".into(),
                        actions: vec![ActionLinkMenuAction {
                            id: "fixture-command".into(),
                            label: "Fixture command".into(),
                            target: target.clone(),
                            mac_format: None,
                            mac_case: None,
                            is_default: true,
                        }],
                    };
                    if via_menu {
                        app.terminal.menus.action_link_menu = Some(menu.clone());
                    }
                    let mut settings = app.settings.summary().clone();
                    settings.terminal_action_links_insert_commands = insert;
                    app.settings.replace_summary(settings);
                    assert!(app.action_link_source_is_active(&id));
                    if via_menu {
                        app.execute_action_link_menu_action(&menu, target, window, cx);
                        assert!(app.terminal.menus.action_link_menu.is_none());
                    } else {
                        app.execute_action_link_target(target, &id, window, cx);
                    }
                    assert!(app.terminal.input.focus.is_focused(window));
                    if insert {
                        assert_eq!(
                            app.terminal.editing.predicted_input().value,
                            "echo action-link"
                        );
                        app.execute_action_link_target(
                            ActionLinkTarget::ExecuteCommand("duplicate".into()),
                            &id,
                            window,
                            cx,
                        );
                        assert_eq!(
                            app.terminal.editing.predicted_input().value,
                            "echo action-link"
                        );
                    }
                    // The sentinel makes an unexpected CR visible without a timeout.
                    app.write_session_protocol_response(&id, b"END").unwrap();
                });
            });
            let expected = if insert {
                b"echo action-linkEND".as_slice()
            } else {
                b"echo action-link\rEND".as_slice()
            };
            let mut actual = vec![0; expected.len()];
            stream.read_exact(&mut actual).unwrap();
            assert_eq!(actual, expected, "insert={insert}, via_menu={via_menu}");
        }
    }
    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            let mut settings = app.settings.summary().clone();
            settings.terminal_action_links_insert_commands = true;
            app.settings.replace_summary(settings);
            for (phase, desynced, alternate, command) in [
                (EditPhase::Uncertain, false, false, "unconfirmed"),
                (EditPhase::Ready, true, false, "desynced"),
                (EditPhase::Ready, false, true, "interactive"),
                (EditPhase::Ready, false, false, "one\ntwo"),
            ] {
                let state = app.terminal.editing.state_mut();
                state.model.clear_input();
                state.model.phase = phase;
                state.model.input.desynced = desynced;
                app.terminal
                    .view
                    .views
                    .get_mut(&id)
                    .unwrap()
                    .protocol_state
                    .alternate_screen = alternate;
                app.execute_action_link_target(
                    ActionLinkTarget::ExecuteCommand(command.into()),
                    &id,
                    window,
                    cx,
                );
            }
            // Ordinary typing still reaches both sessions.
            assert!(app.send_terminal_input(b"END".to_vec(), cx));
        });
    });
    for socket in [&mut stream, &mut peer_stream] {
        let mut actual = [0; 3];
        socket.read_exact(&mut actual).unwrap();
        assert_eq!(&actual, b"END");
    }
    manager.close(&id).unwrap();
    manager.close(&peer).unwrap();
}
