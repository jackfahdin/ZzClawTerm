use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
    ParentElement as _, Render, ScrollDelta, ScrollEvent, StatefulInteractiveElement as _,
    Styled as _, Window, div, point, px,
};
use zzclawterm_terminal::TerminalScreen;

use crate::features::ZzClawTermApp;
use crate::features::test_support::app_with_visible_local_session;
use crate::test_support::{TestAppCleanup, TestConfigDir};

struct PanelHost {
    app: Entity<ZzClawTermApp>,
    background_events: Arc<AtomicUsize>,
}

impl Render for PanelHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.background_events.clone();
        let releases = self.background_events.clone();
        let app = self.app.clone();
        let scrolls = self.background_events.clone();
        let canvas = self.app.update(cx, |app, cx| {
            app.terminal_canvas_for("s1".into(), cx).into_any_element()
        });
        div()
            .id("command-notes-test-host")
            .size_full()
            .flex()
            .on_click(move |_, _, _| {
                clicks.fetch_add(1, Ordering::SeqCst);
            })
            .on_mouse_up(MouseButton::Left, move |event, _, cx| {
                releases.fetch_add(1, Ordering::SeqCst);
                app.update(cx, |app, cx| app.finish_terminal_selection(event, cx));
            })
            .on_scroll(move |_, _, _| {
                scrolls.fetch_add(1, Ordering::SeqCst);
            })
            .child(canvas)
    }
}

#[gpui::test]
fn command_notes_panel_stays_in_the_canvas_and_routes_input_locally(cx: &mut gpui::TestAppContext) {
    let dir = TestConfigDir::new("zzclawterm-command-notes-panel");
    let _cleanup = TestAppCleanup::new(cx);
    cx.update(zzclawterm_ui::init_components);
    let app = app_with_visible_local_session(cx, dir.path(), "s1");
    let (first, second) = app.update(cx, |app, _| {
        let mut screen = TerminalScreen::new(80, 12);
        screen.advance(b"$ \x1b]133;B\x07docker ps -a\r\n\x1b]133;C\x07row1\r\nrow2\r\nrow3\r\n\x1b]133;D;0\x07\x1b]133;A\x07");
        let first_snapshot = screen.viewport_snapshot(0);
        let first = first_snapshot.command_blocks[0].id;
        screen.advance(&b"filler\r\n".repeat(90));
        screen.advance(b"$ \x1b]133;B\x07uname -a\r\n\x1b]133;C\x07Linux\r\n\x1b]133;D;0\x07\x1b]133;A\x07$ ");
        let second = screen.snapshot().command_blocks[1].id;
        screen.set_collapsed_commands([first].into());
        let current = Arc::new(screen.viewport_snapshot(0));
        let view = app.terminal.view.views.get_mut("s1").unwrap();
        view.screen = screen;
        view.command_blocks.collapsed = [first].into();
        view.command_blocks.set_note(first, "containers");
        view.command_blocks.sync_snapshot(&first_snapshot);
        view.command_blocks.set_note(second, "kernel");
        view.command_blocks.sync_snapshot(&current);
        view.frame_snapshot = Some(current);
        view.grid_resize_pending = false;
        (first, second)
    });

    let events = Arc::new(AtomicUsize::new(0));
    let (_, vcx) = cx.add_window_view(|window, cx| {
        let host = cx.new(|_| PanelHost {
            app: app.clone(),
            background_events: events.clone(),
        });
        zzclawterm_ui::zzclaw_root(host, window, cx)
    });
    vcx.run_until_parked();
    vcx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let trigger = vcx.debug_bounds("terminal-command-notes-trigger").unwrap();
    let canvas = vcx.debug_bounds("terminal-canvas-s1").unwrap();
    assert!(canvas.contains(&trigger.center()));
    vcx.simulate_click(trigger.center(), Modifiers::none());
    vcx.run_until_parked();
    vcx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let panel = vcx.debug_bounds("terminal-command-notes-panel").unwrap();
    assert!(panel.left() >= canvas.left() && panel.right() <= canvas.right());
    assert!(panel.top() >= canvas.top() && panel.bottom() <= canvas.bottom());
    assert!(panel.size.width <= px(302.) && panel.size.height < px(220.));
    let header = point(panel.left() + px(40.), panel.top() + px(14.));
    vcx.update(|_, cx| {
        app.update(cx, |app, cx| {
            let mut settings = app.settings.summary().clone();
            settings.interaction_copy_on_select = true;
            app.settings.replace_summary(settings);
            app.terminal.selection.session_id = Some("s1".into());
            app.terminal.selection.selection = Some(crate::models::TerminalSelection::from_range(
                crate::models::TerminalBufferCellPos::new(90, 0),
                crate::models::TerminalBufferCellPos::new(90, 4),
            ));
            cx.write_to_clipboard(gpui::ClipboardItem::new_string("unchanged".into()));
        });
    });
    vcx.simulate_click(header, Modifiers::none());
    vcx.simulate_mouse_down(header, MouseButton::Right, Modifiers::none());
    vcx.simulate_mouse_up(header, MouseButton::Right, Modifiers::none());
    vcx.simulate_event(ScrollEvent {
        position: header,
        delta: ScrollDelta::Lines(point(0., 3.)),
        ..Default::default()
    });
    vcx.run_until_parked();
    assert_eq!(events.load(Ordering::SeqCst), 0);
    vcx.update(|_, cx| {
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some("unchanged")
        );
        let app = app.read(cx);
        assert!(app.terminal.selection.selection.is_some());
        let view = &app.terminal.view.views["s1"];
        assert_eq!(view.scroll_offset, 0);
        let panel = app.terminal.command_notes_panel.as_ref().unwrap();
        assert_eq!(panel.entries.len(), 2);
        assert!(panel.entries[0].preview.contains("docker ps"));
        assert!(panel.entries[0].collapsed);
        assert!(view.scrollback_len_for_ui() > 0);
    });
    let row = vcx.debug_bounds("terminal-command-note-row-idx-0").unwrap();
    vcx.simulate_click(
        point(row.left() + px(24.), row.center().y),
        Modifiers::none(),
    );
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = &app.read(cx).terminal.view.views["s1"];
        assert_eq!(view.command_blocks.selected, Some(first));
        // The canvas resizes the 12-row fixture, but the last worker frame
        // still reports its old history length. Check the visible source row.
        let rows = view.viewport_rows_for_ui();
        let snapshot = view.frame_snapshot.as_ref().unwrap();
        let index = snapshot.display_rows.as_ref().unwrap();
        assert!(view.scroll_offset > 0);
        assert_eq!(index.source_window(view.scroll_offset, rows).start, 0);
        assert!(view.command_blocks.collapsed.contains(&first));
    });
    vcx.simulate_keystrokes("down enter");
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let app = app.read(cx);
        assert_eq!(
            app.terminal.view.views["s1"].command_blocks.selected,
            Some(second)
        );
    });
    vcx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.apply_terminal_command_notes_query("DOCKER".into(), cx);
            let panel = app.terminal.command_notes_panel.as_ref().unwrap();
            assert_eq!(panel.entries.len(), 1);
            assert_eq!(panel.selected, Some(first));
            assert!(!app.command_suggestions_allowed_for_session("s1"));
            app.apply_terminal_command_notes_query("kern".into(), cx);
            assert_eq!(
                app.terminal.command_notes_panel.as_ref().unwrap().selected,
                Some(second)
            );
            app.delete_command_note(second, window, cx);
            assert!(
                app.terminal
                    .command_notes_panel
                    .as_ref()
                    .unwrap()
                    .entries
                    .is_empty()
            );
            assert!(
                app.terminal.view.views["s1"]
                    .command_blocks
                    .note(second)
                    .is_none()
            );
            assert!(
                app.terminal.view.views["s1"]
                    .command_blocks
                    .note(first)
                    .is_some()
            );
        });
    });
    vcx.simulate_keystrokes("escape");
    vcx.run_until_parked();
    vcx.update(|window, cx| {
        let app = app.read(cx);
        assert!(app.terminal.command_notes_panel.is_none());
        assert!(app.terminal.input_focus().is_focused(window));
    });
}
