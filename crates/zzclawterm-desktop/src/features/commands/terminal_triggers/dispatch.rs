use std::time::Instant;

use gpui::{Context, KeyDownEvent, Keystroke, Modifiers};
use zzclawterm_core::quick_command_script::{plan_literal_quick_command, plan_quick_command};
use zzclawterm_core::terminal_macro::trigger::{TriggerAction, TriggerKey};
use zzclawterm_ui::notification::ZzClawNotificationKind;

use crate::features::ZzClawTermApp;

impl ZzClawTermApp {
    pub(in crate::features) fn handle_trigger_matched(
        &mut self,
        session_id: String,
        generation: u64,
        rule_id: String,
        cx: &mut Context<Self>,
    ) {
        self.handle_trigger_matched_at(session_id, generation, rule_id, Instant::now(), cx);
    }

    pub(super) fn handle_trigger_matched_at(
        &mut self,
        session_id: String,
        generation: u64,
        rule_id: String,
        now: Instant,
        cx: &mut Context<Self>,
    ) {
        if self.security.screen_locked() {
            return;
        }
        let Some(state) = self.commands.triggers.sessions.get(&session_id) else {
            return;
        };
        if state.generation != generation
            || state.instance.is_none()
            || self.session.input_instance(&session_id) != state.instance
        {
            return;
        }
        let Some(document) = self
            .commands
            .macros
            .catalog
            .macros
            .iter()
            .find(|m| m.id == rule_id)
        else {
            return;
        };
        let Ok(trigger) = document.trigger_document() else {
            return;
        };
        let connection_id = self
            .session
            .metadata(&session_id)
            .and_then(|m| m.source_connection_id.as_deref());
        if !trigger.enabled
            || !trigger.scope.matches_connection(connection_id)
            || !state.can_fire(&rule_id, &trigger, now)
            || self.trigger_input_blocked(&session_id, &trigger)
        {
            return;
        }
        let state = self
            .commands
            .triggers
            .sessions
            .get_mut(&session_id)
            .expect("current trigger session");
        if state.loop_limit_reached(now) {
            state.tripped_by = Some(document.name.clone());
            let session_name = self
                .session
                .session_info(&session_id)
                .map(|info| info.name.clone())
                .unwrap_or_else(|| session_id.clone());
            let message = rust_i18n::t!(
                "trigger.loopTrippedNotice",
                session = session_name.clone(),
                rule = document.name.clone()
            )
            .into_owned();
            self.shell
                .set_operation(crate::features::shell::status::shell_status!(
                    "trigger.loopTrippedNotice",
                    Attention,
                    session = session_name,
                    rule = document.name.clone()
                ));
            self.reconcile_session_triggers(&session_id);
            self.notify_background_operation(
                format!("trigger-tripped-{session_id}"),
                ZzClawNotificationKind::Warning,
                message,
                cx,
            );
            cx.notify();
            return;
        }
        let Some(payload) = self.encode_trigger_action(&session_id, &trigger.action) else {
            return;
        };
        if !payload.is_empty() && self.write_trigger_input(&session_id, &payload).is_ok() {
            let state = self
                .commands
                .triggers
                .sessions
                .get_mut(&session_id)
                .expect("current trigger session");
            state.sent(rule_id, trigger.one_shot, now);
            if trigger.one_shot {
                self.reconcile_session_triggers(&session_id);
                cx.notify();
            }
        }
    }

    fn trigger_input_blocked(
        &self,
        session_id: &str,
        trigger: &zzclawterm_core::terminal_macro::trigger::TriggerDocument,
    ) -> bool {
        let macros = &self.commands.macros;
        !self.session_supports_terminal_triggers(session_id)
            || self.ensure_terminal_input_allowed(session_id).is_err()
            || self.terminal.has_unsubmitted_manual_input(session_id)
            || self.recording_input_is_sensitive(session_id)
            || (self.session.active_id() == Some(session_id)
                && self.is_credential_prompt_input_mode())
            || self.script_owns_terminal(session_id)
            || macros
                .recording
                .as_ref()
                .is_some_and(|r| r.session == session_id)
            || macros
                .running
                .as_ref()
                .is_some_and(|run| run.session == session_id)
            || macros
                .pending_target
                .as_ref()
                .is_some_and(|(id, _)| id == session_id)
            || self.commands.staged.has_owner(session_id)
            || self.mcp.capabilities.terminal_executions.busy(session_id)
            || self.xymodem_transfer_active(session_id)
            || self.trzsz_transfer_active(session_id)
            || (trigger.ignore_alternate_screen && self.terminal.macro_alternate_screen(session_id))
    }

    pub(super) fn encode_trigger_action(
        &self,
        session_id: &str,
        action: &TriggerAction,
    ) -> Option<Vec<u8>> {
        match action {
            TriggerAction::SendText {
                text,
                append_enter,
                interpret_escapes,
            } => {
                let chunks = if *interpret_escapes {
                    plan_quick_command(text, *append_enter)
                } else {
                    plan_literal_quick_command(text, *append_enter)
                };
                Some(chunks.into_iter().flat_map(|chunk| chunk.bytes).collect())
            }
            TriggerAction::SendKey { key } => match key {
                TriggerKey::Space => Some(b" ".to_vec()),
                other => self.terminal_key_bytes_for_event_for_session(
                    Some(session_id),
                    &KeyDownEvent {
                        keystroke: Keystroke {
                            modifiers: Modifiers {
                                control: other.control(),
                                ..Default::default()
                            },
                            key: other.key_name().into(),
                            key_char: None,
                        },
                        is_held: false,
                        prefer_character_input: false,
                    },
                ),
            },
        }
    }
}
