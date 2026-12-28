use std::collections::BTreeSet;

use gpui::Context;
use rust_i18n::t;
use zzclawterm_core::terminal_macro::TerminalMacro;

use super::{
    ScriptBindings, ScriptTarget,
    ui_state::{ScriptBatch, ScriptBatchSummary},
};
use crate::features::ZzClawTermApp;

impl ZzClawTermApp {
    pub(super) fn queue_script_batch(
        &mut self,
        document: TerminalMacro,
        mut bindings: ScriptBindings,
        targets: Vec<ScriptTarget>,
        alias: String,
        concurrency: usize,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.commands.scripts.ui.batch.is_some() || targets.len() > 256 {
            self.commands.scripts.ui.status = t!("script.batchBusy").into_owned();
            return false;
        }
        let connections = match self
            .snapshot_script_connections(bindings.targets.values().chain(targets.iter()))
        {
            Ok(connections) => connections,
            Err(error) => {
                self.commands.scripts.ui.status = error;
                return false;
            }
        };
        // Every queued root uses the same run-click snapshot, including roots
        // launched after an earlier target completes.
        bindings.frozen_connections = Some(connections);
        let Ok(source) = document.script_source() else {
            self.commands.scripts.ui.status = t!("script.invalidDocument").into_owned();
            return false;
        };
        bindings.frozen_source = Some(source.source.into());
        self.commands.scripts.ui.batch_summary = ScriptBatchSummary {
            total: targets.len(),
            ..Default::default()
        };
        self.commands.scripts.ui.batch = Some(ScriptBatch {
            document,
            bindings,
            alias,
            queued: targets.into(),
            active: BTreeSet::new(),
            concurrency: concurrency.clamp(1, 16),
        });
        self.pump_script_batch(cx);
        true
    }

    pub(in crate::features) fn pump_script_batch(&mut self, cx: &mut Context<Self>) {
        let Some(mut batch) = self.commands.scripts.ui.batch.take() else {
            return;
        };
        if self.security.screen_locked() {
            self.commands.scripts.ui.batch_summary.cancelled +=
                batch.queued.len() + batch.active.len();
            return;
        }
        let completed: Vec<_> = batch
            .active
            .iter()
            .filter_map(|id| {
                self.commands
                    .scripts
                    .runs
                    .iter()
                    .find(|run| run.id == *id && run.finished)
                    .map(|run| (*id, run.status.clone()))
            })
            .collect();
        for (id, status) in completed {
            batch.active.remove(&id);
            match status.as_str() {
                "succeeded" => self.commands.scripts.ui.batch_summary.succeeded += 1,
                "cancelled" => self.commands.scripts.ui.batch_summary.cancelled += 1,
                _ => self.commands.scripts.ui.batch_summary.failed += 1,
            }
        }
        while batch.active.len() < batch.concurrency {
            if self
                .commands
                .scripts
                .runs
                .iter()
                .filter(|run| !run.finished)
                .count()
                >= 16
            {
                break;
            }
            let Some(target) = batch.queued.pop_front() else {
                break;
            };
            let mut bindings = batch.bindings.clone();
            bindings.targets.insert(batch.alias.clone(), target);
            match self.run_terminal_script(&batch.document, bindings, cx) {
                Ok(id) => {
                    batch.active.insert(id);
                }
                Err(error) => {
                    self.commands.scripts.ui.batch_summary.failed += 1;
                    self.commands.scripts.ui.status = error;
                }
            }
        }
        if !batch.queued.is_empty() || !batch.active.is_empty() {
            self.commands.scripts.ui.batch = Some(batch);
        }
        cx.notify();
    }

    pub(in crate::features) fn cancel_script_batch(&mut self) {
        if let Some(batch) = self.commands.scripts.ui.batch.take() {
            self.commands.scripts.ui.batch_summary.cancelled +=
                batch.queued.len() + batch.active.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext, TestAppContext};
    use zzclawterm_core::terminal_macro::TerminalMacro;

    use crate::features::commands::terminal_scripts::{ScriptBindings, ScriptTarget};
    use crate::features::test_support::app_with_visible_local_session;
    use crate::test_support::{TestAppCleanup, TestConfigDir};

    #[test]
    fn batch_freezes_source_and_targets_and_stop_all_discards_pending_runs() {
        let dir = TestConfigDir::new("zzclawterm-script-batch-snapshot");
        let mut cx = TestAppContext::single();
        let _cleanup = TestAppCleanup::new(&cx);
        let app = app_with_visible_local_session(&mut cx, dir.path(), "original");
        cx.update_entity(&app, |app, cx| {
            let mut document = TerminalMacro::new_script("script".into(), "Batch".into(), "sleep(60000);".into());
            let targets = ["a", "b", "c"].into_iter().map(|id| ScriptTarget::Existing {
                session_id: id.into(), instance: 1,
            }).collect();
            app.queue_script_batch(document.clone(), ScriptBindings::default(), targets, "console".into(), 1, cx);
            document.set_script_source("fail(\"changed\");".into()).unwrap();
            app.session.clear_active_session();
            let batch = app.commands.scripts.ui.batch.as_ref().unwrap();
            assert_eq!(batch.active.len(), 1);
            assert_eq!(batch.queued.len(), 2);
            assert_eq!(batch.document.script_source().unwrap().source, "sleep(60000);");
            assert!(matches!(batch.queued.front(), Some(ScriptTarget::Existing {session_id,..}) if session_id == "b"));
            let id = batch.active.first().unwrap();
            assert!(matches!(app.commands.scripts.active[id].bindings.targets.get("console"), Some(ScriptTarget::Existing {session_id,..}) if session_id == "a"));
            app.stop_all_terminal_scripts(cx);
            assert!(app.commands.scripts.ui.batch.is_none());
            assert!(app.commands.scripts.runs.iter().all(|run| run.finished));
            assert_eq!(app.commands.scripts.ui.batch_summary.cancelled, 3);
            app.pump_script_batch(cx);
            assert_eq!(app.commands.scripts.runs.len(), 1);
        });
    }
}
