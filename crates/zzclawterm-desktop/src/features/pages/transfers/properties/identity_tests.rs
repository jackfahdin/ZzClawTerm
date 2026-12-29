use crate::features::pages::transfers::{
    tests_support::browser_entry, transfer_properties_state_from_entry,
};
use crate::features::test_support::app_with_visible_ssh_session;
use crate::test_support::{TestAppCleanup, TestConfigDir};
use gpui::{
    AppContext as _, Context, IntoElement, Render, Styled as _, TestAppContext, VisualTestContext,
    Window, div, px, size,
};
use zzclawterm_files::sftp::{SftpFileProperties, SftpIdentityKind, SftpRemoteIdentity};
use zzclawterm_ui::{ZzClawDialogWindowExt as _, init_components, zzclaw_root};

struct Host;
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            _ = window.draw(cx);
        });
    }
}

#[test]
fn properties_picker_filters_from_the_input_and_escape_keeps_the_dialog_open() {
    let root = TestConfigDir::new("zzclawterm-properties-picker");
    let mut cx = TestAppContext::single();
    let _cleanup = TestAppCleanup::new(&cx);
    cx.update(|cx| {
        init_components(cx);
        cx.set_reduce_motion(true);
    });
    let app = app_with_visible_ssh_session(&mut cx, root.path(), "props");
    app.update(&mut cx, |app, cx| app.sync_component_theme(cx));
    let host = cx.new(|_| Host);
    let (_, cx) = cx.add_window_view(move |window, cx| zzclaw_root(host, window, cx));
    cx.simulate_resize(size(px(900.), px(840.)));
    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            let entry = browser_entry(1);
            let mut state =
                transfer_properties_state_from_entry(entry.clone(), Some("props".into()));
            state.properties = Some(SftpFileProperties {
                name: entry.name,
                path: entry.path,
                file_type: entry.file_type,
                size: entry.size,
                permissions: Some(0o644),
                permissions_symbolic: "rw-r--r--".into(),
                owner: "root".into(),
                group: "staff".into(),
                uid: Some(0),
                gid: Some(50),
                symlink_target: None,
                symlink_target_is_directory: false,
                modified_at: None,
                accessed_at: None,
                raw_path_token: None,
                mtp_object: None,
            });
            state.owner_value = "root".into();
            state.group_value = "staff".into();
            app.transfer.open_properties_dialog(state);
            app.open_transfer_properties_component_dialog(window, cx);
        })
    });
    draw(cx);
    let input = cx.debug_bounds("transfer.properties.owner").unwrap();
    let arrow = cx.debug_bounds("transfer-properties-owner-picker").unwrap();
    assert!(arrow.left() > input.center().x && arrow.right() <= input.right());
    let open = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            app.update(cx, |app, cx| {
                let id = app
                    .transfer
                    .open_identity_picker(SftpIdentityKind::Owner)
                    .unwrap();
                let candidates = vec![
                    SftpRemoteIdentity {
                        id: 0,
                        name: "root".into(),
                    },
                    SftpRemoteIdentity {
                        id: 1000,
                        name: "alice".into(),
                    },
                ];
                assert!(
                    app.transfer
                        .complete_identity_picker(id, Some(candidates.into()))
                );
                let _ = app.focus_text_input_if_present("transfer.properties.owner", window, cx);
                cx.notify();
            })
        });
        draw(cx);
    };
    open(cx);
    let menu = "transfer-properties-owner-menu";
    assert_eq!(cx.debug_bounds(menu).unwrap().left(), input.left());
    assert!(
        cx.debug_bounds("transfer-properties-identity-owner-0")
            .is_some()
    );
    assert!(
        cx.debug_bounds("transfer-properties-identity-owner-1000")
            .is_some()
    );
    cx.simulate_click(arrow.center(), Default::default());
    draw(cx);
    assert!(cx.debug_bounds(menu).is_none());
    open(cx);
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(cx.debug_bounds(menu).is_none());
    cx.update(|window, cx| assert!(window.has_active_zzclaw_dialog(cx)));
    open(cx);
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    });
    cx.simulate_input("100");
    draw(cx);
    assert!(
        cx.debug_bounds("transfer-properties-identity-owner-0")
            .is_none()
    );
    let row = cx
        .debug_bounds("transfer-properties-identity-owner-1000")
        .unwrap();
    cx.simulate_click(row.center(), Default::default());
    draw(cx);
    assert!(cx.debug_bounds(menu).is_none());
    cx.read(|cx| {
        let state = app.read(cx).transfer.properties_dialog().unwrap();
        assert_eq!(state.owner_value, "alice");
        assert_eq!(state.group_value, "staff");
    });
}
