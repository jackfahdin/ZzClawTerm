use std::time::Duration;

use gpui::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, ParentElement as _, Render, Styled as _, TestAppContext, Window,
    div, point, px, size,
};
use zzclawterm_core::get_tracked_command;

use super::search::CommandSuggestionSearchRequest;
use super::state::{CommandSuggestionItem, CommandSuggestionState};
use crate::features::ZzClawTermApp;
use crate::features::test_support::app_with_visible_local_session;
use crate::features::view_widgets::regional_overlay_layer;
use crate::test_support::{TestAppCleanup, TestConfigDir};

struct SuggestionHost {
    app: Entity<ZzClawTermApp>,
    other_focus: FocusHandle,
    right_clicks: usize,
    left_clicks: usize,
}

impl Render for SuggestionHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let overlay = self.app.update(cx, |app, cx| {
            app.ensure_terminal_focus_reporting(window, cx);
            app.command_suggestions_overlay(cx).into_any_element()
        });
        div()
            .size_full()
            .relative()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    this.left_clicks += 1;
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, _| {
                    this.right_clicks += 1;
                }),
            )
            .child(div().track_focus(self.app.read(cx).terminal.input_focus()))
            .child(div().track_focus(&self.other_focus))
            .child(regional_overlay_layer("test-command-suggestions", overlay))
    }
}

fn open_suggestions(
    app: &Entity<ZzClawTermApp>,
    cx: &mut TestAppContext,
) -> CommandSuggestionSearchRequest {
    cx.update_entity(app, |app, cx| {
        app.sync_component_theme(cx);
        app.terminal.layout.session_surface_bounds.insert(
            "s1".into(),
            Bounds::new(point(px(0.), px(0.)), size(px(800.), px(600.))),
        );
        app.note_shell_editing_input(b"echo", cx);
        app.terminal.editing.state_mut().mapping =
            Some(zzclawterm_terminal::editing::InputMapping {
                cells: Vec::new(),
                end: (0, 0),
                row_revisions: Vec::new(),
                anchor: None,
            });
        app.terminal.editing.state_mut().model.phase =
            zzclawterm_core::terminal::editing::EditPhase::Ready;
        app.terminal
            .seed_session_view("s1".into(), "$ echo".into(), "UTF-8");
        app.reconcile_shell_editing("s1", cx);
        let request = app
            .prepare_command_suggestion_search(
                app.terminal.assist.commands.search_generation,
                zzclawterm_core::completion::types::CompletionMode::History,
                cx,
            )
            .expect("typing can start a suggestion search");
        app.terminal.assist.commands.popup = Some(CommandSuggestionState {
            refreshing: false,
            session_id: "s1".into(),
            draft: "echo".into(),
            items: vec![CommandSuggestionItem {
                command: "echo example".into(),
                display: "echo example".into(),
                source: "history".into(),
                score: 1,
                indices: Vec::new(),
                fillable: true,
                description: String::new(),
            }],
            selected_index: None,
            mode: zzclawterm_core::completion::types::CompletionMode::History,
            completion_revision: 0,
            scope: None,
            input_version: 0,
            sync_revision: 0,
        });
        request
    })
}

fn assert_dismissed_without_losing_input(
    app: &mut ZzClawTermApp,
    request: CommandSuggestionSearchRequest,
    cx: &mut Context<ZzClawTermApp>,
) {
    assert!(!app.terminal.command_suggestions_open());
    assert_eq!(
        get_tracked_command(app.terminal.editing.assist_input()),
        "echo"
    );
    app.publish_command_suggestion_search(
        request,
        zzclawterm_core::completion::types::CompletionResult {
            revision: app.commands.completion_runtime().revision(),
            candidates: vec![zzclawterm_core::completion::types::CompletionCandidate {
                display: "echo example".into(),
                insert_text: "echo example".into(),
                description: String::new(),
                range: 0..4,
                kind: zzclawterm_core::completion::types::CandidateKind::History,
                sources: vec![zzclawterm_core::completion::types::CandidateSource::History],
                use_count: 1,
                last_used_at_ms: 1,
                score: 1,
                indices: Vec::new(),
                fillable: true,
                context_priority: 1,
            }],
        },
        Duration::ZERO,
        cx,
    );
    assert!(
        !app.terminal.command_suggestions_open(),
        "late results must stay dismissed"
    );
}

#[test]
fn left_click_outside_dismisses_suggestions_without_blurring_terminal() {
    let dir = TestConfigDir::new("zzclawterm-suggestion-click-dismiss");
    let mut cx = TestAppContext::single();
    let _cleanup = TestAppCleanup::new(&cx);
    let app = app_with_visible_local_session(&mut cx, dir.path(), "s1");
    let request = open_suggestions(&app, &mut cx);
    let (_, cx) = cx.add_window_view({
        let app = app.clone();
        move |_, cx| SuggestionHost {
            app,
            other_focus: cx.focus_handle(),
            right_clicks: 0,
            left_clicks: 0,
        }
    });
    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.report_terminal_focus(true, cx);
            app.handle_native_overlay_outside_mouse_down(
                &MouseDownEvent {
                    position: point(px(700.), px(500.)),
                    button: MouseButton::Right,
                    ..Default::default()
                },
                window,
                cx,
            );
        });
    });
    assert!(app.read_with(cx, |app, _| app.terminal.command_suggestions_open()));
    assert!(app.read_with(cx, |app, _| app.terminal.input.focus_active));
    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.handle_native_overlay_outside_mouse_down(
                &MouseDownEvent {
                    position: point(px(700.), px(500.)),
                    button: MouseButton::Left,
                    ..Default::default()
                },
                window,
                cx,
            );
        });
    });
    assert!(!app.read_with(cx, |app, _| app.terminal.command_suggestions_open()));
    assert!(app.read_with(cx, |app, _| app.terminal.input.focus_active));
    app.update(cx, |app, cx| {
        assert_dismissed_without_losing_input(app, request, cx)
    });
}

#[test]
fn terminal_focus_loss_dismisses_suggestions_and_late_results() {
    let dir = TestConfigDir::new("zzclawterm-suggestion-blur-dismiss");
    let mut cx = TestAppContext::single();
    let _cleanup = TestAppCleanup::new(&cx);
    let app = app_with_visible_local_session(&mut cx, dir.path(), "s1");
    let request = open_suggestions(&app, &mut cx);
    cx.update_entity(&app, |app, cx| {
        app.report_terminal_focus(true, cx);
        assert!(app.terminal.input.focus_active);
        assert!(app.terminal.command_suggestions_open());
        app.report_terminal_focus(false, cx);
        assert!(!app.terminal.input.focus_active);
        assert_dismissed_without_losing_input(app, request, cx)
    });
}
