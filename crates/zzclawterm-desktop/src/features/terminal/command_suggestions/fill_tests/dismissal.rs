use std::time::Duration;

use gpui::{Context, MouseButton, MouseDownEvent, Window, point, px};

use super::{Fixture, PopupView, draw_popup};
use crate::features::ZzClawTermApp;
use crate::features::terminal::command_suggestions::tests::history_search_fixture;
use zzclawterm_core::completion::types::CompletionMode;

#[test]
fn left_press_dismisses_only_outside_the_menu_and_preview() {
    let mut f = Fixture::new();
    f.suggest_in_shell("git", &"git status ".repeat(12));
    let app = f.app.clone();
    let (_, cx) = f.cx.add_window_view(|_, _| PopupView(app.clone()));
    draw_popup(&app, cx);
    let menu = cx.debug_bounds("command-suggestions-overlay").unwrap();
    let preview = cx.debug_bounds("command-suggestion-preview").unwrap();
    let outside = point(px(1.), px(1.));
    for (position, open) in [
        (menu.origin + point(px(10.), px(10.)), true),
        (preview.center(), true),
        (outside, false),
    ] {
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position,
            ..Default::default()
        });
        assert_eq!(
            app.read_with(cx, |app, _| app.terminal.command_suggestions_open()),
            open,
            "left press at {position:?}"
        );
    }
    f.assert_quiet();
}

#[test]
fn native_outside_press_keeps_terminal_focus_and_invalidates_late_results() {
    check_dismissal(true, |app, window, cx| {
        app.handle_native_overlay_outside_mouse_down(
            &MouseDownEvent {
                button: MouseButton::Left,
                position: point(px(1.), px(1.)),
                ..Default::default()
            },
            window,
            cx,
        );
    });
}

#[test]
fn terminal_focus_loss_invalidates_late_results_without_erasing_input() {
    check_dismissal(false, |app, _, cx| app.report_terminal_focus(false, cx));
}

fn check_dismissal(
    stays_focused: bool,
    dismiss: impl FnOnce(&mut ZzClawTermApp, &mut Window, &mut Context<ZzClawTermApp>),
) {
    let mut f = Fixture::new();
    f.suggest_in_shell("git", "git status");
    let app = f.app.clone();
    let (_, cx) = f.cx.add_window_view(|_, _| PopupView(app.clone()));
    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.report_terminal_focus(true, cx);
            let request = app
                .prepare_command_suggestion_search(
                    app.terminal.assist.commands.search_generation,
                    CompletionMode::Token,
                    cx,
                )
                .unwrap();
            assert!(app.terminal.command_suggestions_open());
            dismiss(app, window, cx);
            assert_eq!(app.terminal.input.focus_active, stays_focused);
            assert!(!app.terminal.command_suggestions_open());
            assert_eq!(app.terminal.editing.assist_input().value, "git");
            app.publish_command_suggestion_search(
                request,
                history_search_fixture(
                    "git status",
                    "git",
                    app.commands.completion_runtime().revision(),
                ),
                Duration::ZERO,
                cx,
            );
            assert!(!app.terminal.command_suggestions_open());
        });
    });
    f.assert_quiet();
}
