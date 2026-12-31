#[cfg(test)]
mod tests;
mod view;

use crate::features::{ZzClawTermApp, text_inputs::TextInputSetup};
use crate::models::terminal::command_blocks::{CommandNoteEntry, TerminalCommandBlockState};
use gpui::{Context, FocusHandle, Keystroke, ScrollStrategy, UniformListScrollHandle, Window};
use rust_i18n::t;
use std::sync::Arc;
use zzclawterm_terminal::command_blocks::CommandBlockId;

impl ZzClawTermApp {
    pub(in crate::features) fn focus_terminal_command_notes(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.settings.summary().terminal_show_command_blocks {
            return;
        }
        let Some(session_id) = self.session.active_id_owned() else {
            return;
        };
        let Some(view) = self.terminal.view.views.get(&session_id) else {
            return;
        };
        if view.protocol_state.alternate_screen {
            return;
        }
        let Some((first, _)) = view.command_blocks.note_anchors().next() else {
            self.shell
                .set_status(t!("terminalCtx.noCommandNotes").to_string());
            cx.notify();
            return;
        };
        if self.terminal.search.open {
            self.close_terminal_search(window, cx);
        }
        self.reset_command_notes_panel();
        self.dismiss_command_suggestions(cx);
        self.terminal.focused_command_note = Some((session_id, first));
        window.focus(&self.terminal.input.focus, cx);
        self.notify_active_terminal_surface(cx);
        cx.notify();
    }

    pub(super) fn handle_terminal_command_note_key(
        &mut self,
        key: &Keystroke,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((session_id, id)) = self.terminal.focused_command_note.take() else {
            return false;
        };
        let Some(view) = self.terminal.view.views.get(&session_id).filter(|view| {
            !view.protocol_state.alternate_screen
                && self.session.active_id() == Some(session_id.as_str())
        }) else {
            return false;
        };
        let mut handled = true;
        let next = match key.key.as_str() {
            _ if key.modifiers.control
                || key.modifiers.alt
                || key.modifiers.platform
                || key.modifiers.function
                || key.modifiers.shift =>
            {
                self.terminal.focused_command_note = Some((session_id, id));
                return false;
            }
            "escape" => None,
            "up" => view
                .command_blocks
                .note_anchors()
                .rev()
                .find(|(candidate, _)| *candidate < id)
                .or_else(|| view.command_blocks.note_anchors().next_back())
                .map(|(id, _)| id),
            "down" => view
                .command_blocks
                .note_anchors()
                .find(|(candidate, _)| *candidate > id)
                .or_else(|| view.command_blocks.note_anchors().next())
                .map(|(id, _)| id),
            "enter" => {
                self.jump_to_terminal_note(&session_id, id, cx);
                Some(id)
            }
            _ => {
                handled = false;
                None
            }
        };
        self.terminal.focused_command_note = next.map(|id| (session_id, id));
        self.notify_active_terminal_surface(cx);
        cx.notify();
        handled
    }
}

const NOTES_QUERY: &str = "terminal.command-notes.search";

pub(super) struct CommandNotesPanel {
    pub(super) session_id: String,
    query: String,
    selected: Option<CommandBlockId>,
    revision: Option<u64>,
    entries: Arc<[CommandNoteEntry]>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
}

impl CommandNotesPanel {
    fn refresh(&mut self, blocks: &TerminalCommandBlockState) {
        if self.revision == Some(blocks.note_revision()) {
            return;
        }
        self.entries = blocks.note_entries(&self.query);
        self.revision = Some(blocks.note_revision());
        let index = self.selected_index().unwrap_or(0);
        self.select_index(index);
    }

    fn selected_index(&self) -> Option<usize> {
        let id = self.selected?;
        self.entries
            .binary_search_by_key(&id, |entry| entry.id)
            .ok()
    }

    fn select_index(&mut self, index: usize) {
        self.selected = self.entries.get(index).map(|entry| entry.id);
        if self.selected.is_some() {
            self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        }
    }

    fn move_selection(&mut self, down: bool) {
        let count = self.entries.len();
        if count == 0 {
            return;
        }
        let i = self.selected_index().unwrap_or(0);
        self.select_index(if down {
            (i + 1) % count
        } else {
            (i + count - 1) % count
        });
    }
}

impl ZzClawTermApp {
    pub(super) fn command_notes_panel_needs_refresh(&self, session_id: &str) -> bool {
        self.terminal
            .command_notes_panel
            .as_ref()
            .is_some_and(|panel| {
                panel.session_id == session_id
                    && self
                        .terminal
                        .view
                        .views
                        .get(session_id)
                        .is_some_and(|view| {
                            !view.protocol_state.alternate_screen
                                && panel.revision != Some(view.command_blocks.note_revision())
                        })
            })
    }

    pub(super) fn reset_command_notes_panel(&mut self) {
        if self.terminal.command_notes_panel.take().is_some() {
            self.forget_text_inputs("terminal.command-notes.");
        }
    }

    fn close_command_notes_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_command_notes_panel();
        window.focus(&self.terminal.input.focus, cx);
        cx.notify();
    }

    pub(in crate::features) fn toggle_terminal_command_notes_panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.terminal.command_notes_panel.is_some() {
            self.close_command_notes_panel(window, cx);
            return;
        }
        if !self.settings.summary().terminal_show_command_blocks {
            return;
        }
        let Some(session_id) = self.session.active_id_owned() else {
            return;
        };
        let Some(view) = self.terminal.view.views.get(&session_id) else {
            return;
        };
        if view.protocol_state.alternate_screen {
            return;
        }

        let mut panel = CommandNotesPanel {
            session_id,
            query: String::new(),
            selected: view.command_blocks.selected,
            revision: None,
            entries: Arc::from([]),
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
        };
        panel.refresh(&view.command_blocks);
        if self.terminal.search.open {
            self.close_terminal_search(window, cx);
        }
        self.terminal.focused_command_note = None;
        self.dismiss_command_suggestions(cx);
        self.terminal.menus.actions_open = false;
        if panel.entries.is_empty() {
            window.focus(&panel.focus, cx);
        } else {
            let input = self.text_input(
                NOTES_QUERY,
                "",
                TextInputSetup::placeholder(t!("terminalCommandNotes.searchPlaceholder")),
                cx,
            );
            let input = input.downgrade();
            window.defer(cx, move |window, cx| {
                let _ = input.update(cx, |field, cx| field.focus_with_cursor_at_end(window, cx));
            });
        }
        self.terminal.command_notes_panel = Some(panel);
        self.notify_active_terminal_surface(cx);
        cx.notify();
    }

    pub(in crate::features) fn apply_terminal_command_notes_query(
        &mut self,
        text: String,
        cx: &mut Context<Self>,
    ) {
        let Some(panel) = self.terminal.command_notes_panel.as_mut() else {
            return;
        };
        if text == panel.query {
            return;
        }
        let Some(view) = self.terminal.view.views.get(&panel.session_id) else {
            return;
        };
        panel.query = text;
        panel.selected = None;
        panel.revision = None;
        panel.refresh(&view.command_blocks);
        cx.notify();
    }

    fn move_command_note(&mut self, down: bool, cx: &mut Context<Self>) {
        if let Some(panel) = &mut self.terminal.command_notes_panel {
            panel.move_selection(down);
            cx.notify();
        }
    }

    fn activate_command_note(&mut self, clicked: Option<CommandBlockId>, cx: &mut Context<Self>) {
        let Some(panel) = &mut self.terminal.command_notes_panel else {
            return;
        };
        let Some(id) = clicked.or(panel.selected) else {
            return;
        };
        let Ok(index) = panel.entries.binary_search_by_key(&id, |entry| entry.id) else {
            return;
        };
        panel.select_index(index);
        let session_id = panel.session_id.clone();
        let app = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = app.update(cx, |this, cx| {
                if this.session.active_id() == Some(&session_id)
                    && this
                        .terminal
                        .command_notes_panel
                        .as_ref()
                        .is_some_and(|panel| {
                            panel.session_id == session_id && panel.selected == Some(id)
                        })
                {
                    this.jump_to_terminal_note(&session_id, id, cx);
                }
            });
        });
        cx.notify();
    }

    fn delete_command_note(
        &mut self,
        id: CommandBlockId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(panel) = &mut self.terminal.command_notes_panel else {
            return;
        };
        if self.session.active_id() != Some(&panel.session_id) {
            return;
        }
        let Some(view) = self.terminal.view.views.get_mut(&panel.session_id) else {
            return;
        };
        view.command_blocks.set_note(id, "");
        panel.refresh(&view.command_blocks);
        if view.command_blocks.note_count() == 0 && panel.query.is_empty() {
            window.focus(&panel.focus, cx);
        }
        self.notify_active_terminal_surface(cx);
        cx.notify();
    }
}
