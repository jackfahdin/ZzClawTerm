use crate::features::ZzClawTermApp;
use gpui::{Context, Keystroke, Window};
use rust_i18n::t;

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
