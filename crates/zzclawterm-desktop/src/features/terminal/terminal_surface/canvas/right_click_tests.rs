use std::path::Path;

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
