use std::sync::atomic::{AtomicU64, Ordering};

use gpui::Context;
use zzclawterm_core::automation::trigger_matcher::TriggerMatcherSpec;
use zzclawterm_core::models::ssh_runtime::SshRuntimeMode;
use zzclawterm_core::terminal_macro::trigger::TriggerDocument;

use crate::features::ZzClawTermApp;
use crate::features::commands::terminal_triggers::SessionTriggerSummary;
use crate::models::SessionLaunchConfig;

impl ZzClawTermApp {
    pub(super) fn session_supports_terminal_triggers(&self, session_id: &str) -> bool {
        self.session.metadata(session_id).is_some_and(|metadata| {
            metadata.ssh_runtime_mode() != Some(SshRuntimeMode::Sftp)
                && matches!(
                    metadata.launch_config,
                    SessionLaunchConfig::Local(_)
                        | SessionLaunchConfig::Ssh(_)
                        | SessionLaunchConfig::Et(_)
                        | SessionLaunchConfig::Mosh(_)
                        | SessionLaunchConfig::Telnet(_)
                        | SessionLaunchConfig::Serial(_)
                        | SessionLaunchConfig::AdbShell(_)
                )
        })
    }

    pub(super) fn matching_trigger_documents_for_session(
        &self,
        session_id: &str,
    ) -> Vec<(String, TriggerDocument)> {
        if !self.session_supports_terminal_triggers(session_id) {
            return Vec::new();
        }
        let connection_id = self
            .session
            .metadata(session_id)
            .and_then(|metadata| metadata.source_connection_id.as_deref());
        let one_shot_fired = self
            .commands
            .triggers
            .sessions
            .get(session_id)
            .map(|state| &state.one_shot_fired);

        let mut matched = Vec::new();
        for document in &self.commands.macros.catalog.macros {
            if !document.is_trigger() {
                continue;
            }
            let Ok(trigger) = document.trigger_document() else {
                continue;
            };
            if !trigger.enabled || trigger.validate_settings().is_err() {
                continue;
            }
            if !trigger.scope.matches_connection(connection_id) {
                continue;
            }
            if trigger.one_shot && one_shot_fired.is_some_and(|fired| fired.contains(&document.id))
            {
                continue;
            }
            matched.push((document.id.clone(), trigger));
        }
        matched
    }

    pub(in crate::features) fn session_triggers_summary(
        &self,
        session_id: &str,
    ) -> SessionTriggerSummary {
        self.commands
            .triggers
            .sessions
            .get(session_id)
            .map(|state| SessionTriggerSummary {
                active_rules: state.active_rules,
                muted: state.muted,
                tripped: state.tripped_by.is_some(),
            })
            .unwrap_or_default()
    }

    pub(in crate::features) fn reconcile_terminal_triggers(&mut self) {
        for session_id in self.session.session_order().to_vec() {
            self.reconcile_session_triggers(&session_id);
        }
    }

    pub(in crate::features) fn reconcile_session_triggers(&mut self, session_id: &str) {
        // Event queues travel with tabs. A window-local counter could accept
        // stale matches from an unrelated catalog in another window.
        static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);
        let rules = self.matching_trigger_documents_for_session(session_id);
        if rules.is_empty() && !self.commands.triggers.sessions.contains_key(session_id) {
            return;
        }
        let generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        let state = self
            .commands
            .triggers
            .sessions
            .entry(session_id.to_owned())
            .or_default();
        state.generation = generation;
        state.instance = self.session.registered_input_instance(session_id);
        state.active_rules = rules.len();
        if rules.is_empty()
            || self.security.screen_locked()
            || state.muted
            || state.tripped_by.is_some()
        {
            self.terminal.clear_session_triggers(session_id.to_owned());
            return;
        }
        let specs = rules
            .into_iter()
            .map(|(rule_id, trigger)| TriggerMatcherSpec {
                rule_id,
                match_mode: trigger.match_mode,
                pattern: trigger.pattern,
                case_sensitive: trigger.case_sensitive,
                ignore_alternate_screen: trigger.ignore_alternate_screen,
            })
            .collect();
        self.terminal
            .set_session_triggers(session_id.to_owned(), generation, specs);
    }

    pub(in crate::features) fn cleanup_trigger_session(&mut self, session_id: &str) {
        self.commands.triggers.sessions.remove(session_id);
    }

    pub(in crate::features) fn toggle_session_triggers_muted(
        &mut self,
        session_id: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(state) = self.commands.triggers.sessions.get_mut(session_id) else {
            return;
        };
        if state.tripped_by.take().is_some() || state.muted {
            state.recent_fires.clear();
            state.muted = false;
        } else {
            state.muted = true;
        }
        self.reconcile_session_triggers(session_id);
        cx.notify();
    }
}
