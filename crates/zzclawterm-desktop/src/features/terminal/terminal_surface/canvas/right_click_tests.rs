use gpui::{Bounds, ClipboardItem, Point, Size};
use std::io::Read;
use std::net::TcpListener;
use std::path::Path;
use std::time::Duration;
use zzclawterm_transport::TelnetSessionConfig;

use gpui::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, MouseButton, MouseDownEvent, Render,
    TestAppContext, VisualTestContext, Window, div, prelude::*, px,
};
use zzclawterm_core::TerminalRightClickAction;
use zzclawterm_ui::zzclaw_root;

use crate::features::ZzClawTermApp;
use crate::features::test_support::app_with_visible_local_session;
use crate::models::TerminalProtocolState;
use crate::test_support::{TestAppCleanup, TestConfigDir};

struct TerminalCanvasFixture {
    app: Entity<ZzClawTermApp>,
}

impl Render for TerminalCanvasFixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let canvas = self.app.update(cx, |app, cx| {
            app.terminal_canvas_for("session".to_string(), cx)
                .into_any_element()
        });
        div().w(px(800.)).h(px(600.)).child(canvas)
    }
}

fn terminal_canvas_test_window<'a>(
    cx: &'a mut TestAppContext,
    root: &Path,
    action: TerminalRightClickAction,
    mouse_reporting: bool,
) -> (Entity<ZzClawTermApp>, &'a mut VisualTestContext) {
    let app = app_with_visible_local_session(cx, root, "session");
    app.update(cx, |app, cx| {
        app.sync_component_theme(cx);
        let mut settings = app.settings.summary().clone();
        settings.interaction_terminal_right_click_action = action;
        settings.interaction_mouse_events_require_alt = false;
        app.settings.replace_summary(settings);
        app.terminal
            .view
            .views
            .get_mut("session")
            .expect("terminal fixture view")
            .protocol_state = TerminalProtocolState {
            mouse_reporting,
            ..TerminalProtocolState::default()
        };
    });
    let fixture_app = app.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        cx.observe(&fixture_app, |_, _, cx| cx.notify()).detach();
        let fixture = cx.new(|_| TerminalCanvasFixture { app: fixture_app });
        zzclaw_root(fixture, window, cx)
    });
    draw_terminal_canvas(vcx);
    (app, vcx)
}

fn draw_terminal_canvas(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });
}

fn terminal_right_click(cx: &mut VisualTestContext, modifiers: Modifiers) {
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Right,
        position: gpui::point(px(100.), px(100.)),
        modifiers,
        click_count: 1,
        first_mouse: false,
    });
    draw_terminal_canvas(cx);
}

fn write_multiline_clipboard(cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string("first\nsecond".into()));
    });
}

fn open_find_using_context_menu(app: &Entity<ZzClawTermApp>, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("down down enter");
    draw_terminal_canvas(cx);
    assert!(app.read_with(cx, |app, _| app.terminal.search.open));
}

#[test]
fn modified_right_click_opens_the_local_menu_for_every_preference() {
    for action in [
        TerminalRightClickAction::Paste,
        TerminalRightClickAction::None,
        TerminalRightClickAction::Menu,
    ] {
        for modifiers in [Modifiers::control(), Modifiers::command()] {
            for reporting in [false, true] {
                let root = TestConfigDir::new("zzclawterm-terminal-modified-right");
                let mut cx = TestAppContext::single();
                let _cleanup = TestAppCleanup::new(&cx);
                let (app, vcx) =
                    terminal_canvas_test_window(&mut cx, root.path(), action, reporting);
                write_multiline_clipboard(vcx);
                terminal_right_click(vcx, modifiers);
                app.read_with(vcx, |app, _| {
                    assert_eq!(app.shell.status(), "terminal context menu opened");
                    assert!(app.terminal.selection.mouse_report_button.is_none());
                });
                open_find_using_context_menu(&app, vcx);
            }
        }
    }
}

#[test]
fn plain_right_click_follows_the_terminal_preference() {
    for action in [
        TerminalRightClickAction::Paste,
        TerminalRightClickAction::None,
        TerminalRightClickAction::Menu,
    ] {
        let root = TestConfigDir::new("zzclawterm-terminal-plain-right");
        let mut cx = TestAppContext::single();
        let _cleanup = TestAppCleanup::new(&cx);
        let (app, vcx) = terminal_canvas_test_window(&mut cx, root.path(), action, false);
        write_multiline_clipboard(vcx);
        let before = app.read_with(vcx, |app, _| app.shell.status().to_string());
        terminal_right_click(vcx, Modifiers::default());
        let status = app.read_with(vcx, |app, _| app.shell.status().to_string());
        match action {
            TerminalRightClickAction::Menu => {
                assert_eq!(status, "terminal context menu opened");
                open_find_using_context_menu(&app, vcx);
                continue;
            }
            TerminalRightClickAction::Paste => {
                assert_eq!(status, "multi-line paste confirmation opened")
            }
            TerminalRightClickAction::None => assert_eq!(status, before),
        }
        vcx.simulate_keystrokes("down down enter");
        draw_terminal_canvas(vcx);
        assert!(!app.read_with(vcx, |app, _| app.terminal.search.open));
    }
}

const SGR_MOUSE: &str = "\x1b[?1000;1006h";
const PASTE: TerminalRightClickAction = TerminalRightClickAction::Paste;

#[test]
fn right_click_paste_yields_to_alt_with_either_mouse_reporting_setting() {
    for require_alt in [false, true] {
        assert_eq!(
            right_click(
                PASTE,
                require_alt,
                Modifiers::default(),
                SGR_MOUSE,
                "payload"
            ),
            b"payload"
        );
        // Alt is released before mouse-up. The captured button still needs a release.
        assert_eq!(
            right_click(PASTE, require_alt, Modifiers::alt(), SGR_MOUSE, "payload"),
            b"\x1b[<10;3;1M\x1b[<2;3;1m"
        );
        assert_eq!(
            right_click(PASTE, require_alt, Modifiers::alt(), "", "payload"),
            b"payload"
        );
    }
}

#[test]
fn other_right_click_actions_still_report_both_press_and_release() {
    for action in [
        TerminalRightClickAction::Menu,
        TerminalRightClickAction::None,
    ] {
        assert_eq!(
            right_click(action, false, Modifiers::default(), SGR_MOUSE, "payload"),
            b"\x1b[<2;3;1M\x1b[<2;3;1m"
        );
    }
}

#[test]
fn right_click_respects_bracketed_paste_empty_clipboard_and_multiline_review() {
    let plain = Modifiers::default();
    assert_eq!(
        right_click(PASTE, false, plain, "\x1b[?1002;1006;2004h", "payload"),
        b"\x1b[200~payload\x1b[201~"
    );
    assert_eq!(
        right_click(PASTE, false, plain, "\x1b[?1000h", "payload"),
        b"payload"
    );
    assert!(right_click(PASTE, false, plain, SGR_MOUSE, "").is_empty());
    assert!(right_click(PASTE, false, plain, SGR_MOUSE, "one\ntwo").is_empty());
}

struct RightClickHost {
    app: Entity<ZzClawTermApp>,
    session_id: String,
}

impl Render for RightClickHost {
    fn render(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        let session_id = self.session_id.clone();
        let canvas = self.app.update(cx, |app, cx| {
            app.terminal_canvas_for(session_id, cx).into_any_element()
        });
        // The workspace normally owns the release listener outside the canvas.
        let app = self.app.clone();
        gpui::div().size_full().flex().child(canvas).on_mouse_up(
            MouseButton::Right,
            move |event, _, cx| {
                app.update(cx, |app, cx| app.finish_terminal_mouse_report(event, cx));
            },
        )
    }
}

fn right_click(
    action: TerminalRightClickAction,
    require_alt: bool,
    modifiers: Modifiers,
    protocol: &str,
    clipboard: &str,
) -> Vec<u8> {
    let dir = TestConfigDir::new("zzclawterm-terminal-right-click-paste");
    let mut cx = TestAppContext::single();
    let _cleanup = TestAppCleanup::new(&cx);
    cx.update(zzclawterm_ui::init_components);
    let app = app_with_visible_local_session(&mut cx, dir.path(), "s1");
    let manager = cx.update_entity(&app, |app, _| app.session.manager_handle());
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let info = manager
        .create_telnet_session(TelnetSessionConfig {
            host: "127.0.0.1".into(),
            port: listener.local_addr().unwrap().port(),
            raw_tcp: true,
            ..TelnetSessionConfig::default()
        })
        .unwrap();
    let (mut peer, _) = listener.accept().unwrap();
    peer.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    cx.update_entity(&app, |app, _| {
        let metadata = app.session.metadata("s1").unwrap().clone();
        app.session.register_session_metadata(&info.id, metadata);
        app.session.select_active_session(&info.id);
        app.terminal.layout.surface_bounds = Some(Bounds {
            origin: Point::default(),
            size: Size {
                width: px(800.0),
                height: px(600.0),
            },
        });
        app.terminal
            .seed_session_view(info.id.clone(), format!("{protocol}prompt"), "UTF-8");
        assert_eq!(
            app.terminal_protocol_state_for_session(&info.id)
                .mouse_reporting,
            !protocol.is_empty()
        );
        let mut settings = app.settings.summary().clone();
        settings.interaction_terminal_right_click_action = action;
        settings.interaction_mouse_events_require_alt = require_alt;
        settings.terminal_show_multi_line_paste_dialog = true;
        app.settings.replace_summary(settings);
    });
    let (_, vcx) = cx.add_window_view({
        let app = app.clone();
        let session_id = info.id.clone();
        move |window, cx| {
            let host = cx.new(|_| RightClickHost { app, session_id });
            zzclaw_root(host, window, cx)
        }
    });
    let position = vcx.update(|window, cx| {
        _ = window.draw(cx);
        cx.write_to_clipboard(ClipboardItem::new_string(clipboard.into()));
        let geometry = app
            .read(cx)
            .terminal_hit_test_geometry_for_session(Some(&info.id), cx)
            .unwrap();
        Point {
            x: geometry.bounds.origin.x
                + px(geometry.padding_left + geometry.gutter + 2.5 * geometry.cell_w),
            y: geometry.bounds.origin.y
                + px(geometry.padding_top + geometry.visual_y_offset + 0.5 * geometry.cell_h),
        }
    });
    vcx.simulate_mouse_down(position, MouseButton::Right, modifiers);
    // Release Alt before the mouse-up to cover the captured-release path.
    vcx.simulate_mouse_up(position, MouseButton::Right, gpui::Modifiers::default());
    vcx.run_until_parked();
    assert_eq!(
        vcx.update(|_, cx| app.read(cx).terminal.selection.mouse_report_button),
        None
    );
    vcx.update(|_, cx| {
        app.update(cx, |app, _| {
            assert_eq!(
                app.terminal.paste.editor.is_some(),
                clipboard.contains('\n')
            );
            app.write_session_protocol_response(&info.id, b"CLICK")
                .unwrap();
        });
    });
    let mut received = Vec::new();
    let mut byte = [0u8; 1];
    while !received.ends_with(b"CLICK") {
        peer.read_exact(&mut byte)
            .unwrap_or_else(|error| panic!("session received no sentinel bytes: {error}"));
        received.push(byte[0]);
    }
    manager.close(&info.id).unwrap();
    received.truncate(received.len() - b"CLICK".len());
    received
}
