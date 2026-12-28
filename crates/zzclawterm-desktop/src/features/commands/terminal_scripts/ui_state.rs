use std::collections::{BTreeSet, VecDeque};

use gpui::{Entity, Subscription, Task};
use zzclawterm_automation_runtime::syntax::{BindingRequirement, Diagnostic, Program};
use zzclawterm_core::terminal_macro::TerminalMacro;
use zzclawterm_ui::{ZzClawDocumentEditorState, document_snapshot::ZzClawDocumentSnapshot};

use super::{ScriptBindings, ScriptTarget};
use crate::models::CredentialAutofillTarget;

#[derive(Default)]
pub(in crate::features) struct ScriptUiState {
    pub busy: bool,
    pub status: String,
    pub generation: u64,
    pub editor_generation: u64,
    pub editor: Option<ScriptEditor>,
    pub pending: Option<ScriptRunPrompt>,
    pub batch: Option<ScriptBatch>,
    pub selected_run: Option<u64>,
    pub batch_summary: ScriptBatchSummary,
}

pub(in crate::features) struct ScriptEditor {
    pub document: TerminalMacro,
    pub expected: Option<TerminalMacro>,
    /// A mounted editor is tied to its native window. Only one variant owns the
    /// editable source; the document is metadata and a persistence snapshot.
    pub source: ScriptSource,
    pub diagnostics: Vec<Diagnostic>,
    pub dirty: bool,
    pub checks: ScriptEditorChecks,
}

#[derive(Default)]
pub(in crate::features) struct ScriptEditorChecks {
    pub revision: u64,
    pub next_request: u64,
    pub pending: Option<ScriptEditorCheck>,
    pub in_flight: Option<u64>,
    pub debounce: Option<Task<()>>,
    pub status: String,
}

pub(in crate::features) struct ScriptEditorCheck {
    pub id: u64,
    pub revision: u64,
    pub snapshot: ZzClawDocumentSnapshot,
    pub run: Option<TerminalMacro>,
    pub run_request: Option<u64>,
    pub ready: bool,
}

impl ScriptEditorChecks {
    pub fn queue(
        &mut self,
        snapshot: ZzClawDocumentSnapshot,
        run: Option<TerminalMacro>,
        immediate: bool,
    ) -> u64 {
        self.next_request += 1;
        self.pending = Some(ScriptEditorCheck {
            id: self.next_request,
            revision: self.revision,
            snapshot,
            run,
            run_request: None,
            ready: immediate,
        });
        self.next_request
    }

    pub fn take_ready(&mut self) -> Option<ScriptEditorCheck> {
        if self.in_flight.is_some() || !self.pending.as_ref().is_some_and(|pending| pending.ready) {
            return None;
        }
        let pending = self.pending.take()?;
        self.in_flight = Some(pending.id);
        Some(pending)
    }
}

pub(in crate::features) enum ScriptSource {
    Dormant(String),
    Mounted {
        entity: Entity<ZzClawDocumentEditorState>,
        _subscription: Subscription,
    },
}

#[derive(Clone)]
pub(in crate::features) enum BindingValue {
    Target(super::ScriptTarget),
    Secret(CredentialAutofillTarget),
}

#[derive(Clone)]
pub(in crate::features) struct BindingChoice {
    pub label: String,
    pub value: BindingValue,
}

pub(in crate::features) struct ScriptBindingRow {
    pub requirement: BindingRequirement,
    pub choices: Vec<BindingChoice>,
    pub selected: Option<usize>,
    pub batch_selected: BTreeSet<usize>,
}

pub(in crate::features) struct ScriptRunPrompt {
    pub program: std::sync::Arc<Program>,
    pub document: TerminalMacro,
    pub rows: Vec<ScriptBindingRow>,
    pub batch: bool,
    pub batch_alias: Option<String>,
    pub concurrency: String,
    pub target_query: String,
}

pub(in crate::features) struct ScriptBatch {
    pub document: TerminalMacro,
    pub bindings: ScriptBindings,
    pub alias: String,
    pub queued: VecDeque<ScriptTarget>,
    pub active: BTreeSet<u64>,
    pub concurrency: usize,
}

#[derive(Default)]
pub(in crate::features) struct ScriptBatchSummary {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub cancelled: usize,
}
