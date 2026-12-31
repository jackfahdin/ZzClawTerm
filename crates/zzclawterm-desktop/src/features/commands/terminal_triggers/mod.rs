//! Desktop state, arbitration, and UI for passive terminal output triggers.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use zzclawterm_core::terminal_macro::TerminalMacro;
use zzclawterm_core::terminal_macro::trigger::{TriggerDocument, TriggerValidationError};

mod dispatch;
mod editor;
mod runtime;
#[cfg(test)]
mod tests;
mod view;

pub(in crate::features) use view::trigger_action_summary as view_action_summary;

pub(super) const TRIGGER_LOOP_WINDOW: Duration = Duration::from_secs(5);
pub(super) const TRIGGER_LOOP_MAX_FIRES: usize = 30;

#[derive(Clone, Copy, Default)]
pub(in crate::features) struct SessionTriggerSummary {
    pub active_rules: usize,
    pub muted: bool,
    pub tripped: bool,
}

#[derive(Default)]
pub(in crate::features) struct TriggerSessionRuntime {
    generation: u64,
    instance: Option<u64>,
    active_rules: usize,
    muted: bool,
    tripped_by: Option<String>,
    last_fired: HashMap<String, Instant>,
    one_shot_fired: HashSet<String>,
    recent_fires: VecDeque<Instant>,
}

impl TriggerSessionRuntime {
    fn can_fire(&self, id: &str, trigger: &TriggerDocument, now: Instant) -> bool {
        !(self.muted
            || self.tripped_by.is_some()
            || (trigger.one_shot && self.one_shot_fired.contains(id))
            || self.last_fired.get(id).is_some_and(|last| {
                now.saturating_duration_since(*last) < Duration::from_millis(trigger.cooldown_ms)
            }))
    }

    fn loop_limit_reached(&mut self, now: Instant) -> bool {
        while self
            .recent_fires
            .front()
            .is_some_and(|ts| now.saturating_duration_since(*ts) >= TRIGGER_LOOP_WINDOW)
        {
            self.recent_fires.pop_front();
        }
        self.recent_fires.len() >= TRIGGER_LOOP_MAX_FIRES
    }

    fn sent(&mut self, id: String, one_shot: bool, now: Instant) {
        self.last_fired.insert(id.clone(), now);
        self.recent_fires.push_back(now);
        if one_shot {
            self.one_shot_fired.insert(id);
        }
    }
}

pub(in crate::features) struct TriggerEditorState {
    pub document: TerminalMacro,
    pub expected: Option<TerminalMacro>,
    pub draft: TriggerDocument,
    saved_draft: TriggerDocument,
    pub cooldown_input: String,
    pub connection_query: String,
    pub validation_error: Option<TriggerValidationError>,
}

impl TriggerEditorState {
    pub(super) fn from_document(
        document: TerminalMacro,
        expected: Option<TerminalMacro>,
    ) -> Option<Self> {
        let draft = document.trigger_document().ok()?.normalized();
        let cooldown_input = draft.cooldown_ms.to_string();
        let validation_error = draft.validate().err();
        Some(Self {
            document,
            expected,
            saved_draft: draft.clone(),
            draft,
            cooldown_input,
            connection_query: String::new(),
            validation_error,
        })
    }

    fn validate_draft(&mut self) {
        match self.cooldown_input.trim().parse::<u64>() {
            Ok(ms) => self.draft.cooldown_ms = ms,
            Err(_) => {
                self.validation_error = Some(TriggerValidationError::CooldownOutOfRange);
                return;
            }
        }
        self.validation_error = self.draft.validate().err();
    }

    // A write completes asynchronously. Refresh only the baseline so edits
    // made after the submission stay dirty and survive navigation.
    fn remember_saved(&mut self, submitted: &TerminalMacro) {
        if let Ok(rule) = submitted.trigger_document() {
            self.saved_draft = rule;
            self.expected = Some(submitted.clone());
            self.document.steps.clone_from(&submitted.steps);
        }
    }

    pub(in crate::features) fn is_dirty(&self) -> bool {
        self.expected.as_ref().is_none_or(|saved| {
            self.document != *saved
                || self.cooldown_input.trim().parse::<u64>() != Ok(self.draft.cooldown_ms)
                || self.saved_draft != self.draft
        })
    }
}

#[derive(Default)]
pub(in crate::features) struct TriggerFeatureState {
    sessions: HashMap<String, TriggerSessionRuntime>,
    pub(in crate::features) editor: Option<TriggerEditorState>,
    pub(in crate::features) status: String,
}

impl TriggerFeatureState {
    pub(in crate::features) fn take_sessions(
        &mut self,
        ids: &[String],
    ) -> Vec<(String, TriggerSessionRuntime)> {
        ids.iter()
            .filter_map(|id| self.sessions.remove(id).map(|state| (id.clone(), state)))
            .collect()
    }

    pub(in crate::features) fn accept_sessions(
        &mut self,
        sessions: Vec<(String, TriggerSessionRuntime)>,
    ) {
        self.sessions.extend(sessions);
    }

    pub(in crate::features) fn toggle_blocked(&self, document: &TerminalMacro) -> bool {
        self.editor.as_ref().is_some_and(|editor| {
            editor.document.id == document.id
                && (editor.is_dirty() || editor.expected.as_ref() != Some(document))
        })
    }

    pub(in crate::features) fn tripped_by(&self, id: &str) -> Option<&str> {
        self.sessions.get(id)?.tripped_by.as_deref()
    }

    pub(in crate::features) fn rekey_session(&mut self, old_id: &str, new_id: &str) {
        if let Some(mut state) = self.sessions.remove(old_id) {
            state.recent_fires.clear();
            self.sessions.insert(new_id.to_owned(), state);
        }
    }
}
