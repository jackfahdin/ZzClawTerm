//! Import parsing, planning and the single writing transaction.
//!
//! The wizard in `features/panels/import_wizard` owns all state; this module
//! only performs the blocking work: browse for files, parse the chosen source,
//! recompute plans when the catalog moved, and commit once.

use rust_i18n::t;

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use zzclawterm_core::PreparedSessionImport;
use zzclawterm_core::SecretString;
use zzclawterm_core::session_import::credential_plan::{CredentialPlan, plan_credentials};
use zzclawterm_core::session_import::dedupe::{
    CatalogFingerprint, ImportCatalog, ImportPlan, plan_import,
};
use zzclawterm_core::session_import::mobaxterm::{
    MobaXtermCredentialDiagnosticKind, prepare_mobaxterm_import,
};
use zzclawterm_core::session_import::{
    JsonSessionSource, SessionImportError, SessionImportNoticeKind, SessionImportOptions,
    prepare_json_session_import, prepare_session_import, prepare_windterm_preview,
};
use zzclawterm_store::{
    ImportCommitReport, ImportOutcomeTarget, ImportProgress, ImportProgressPhase,
    StoreBlockingClient, StoreDomain,
};

use gpui::{Context, PathPromptOptions, SharedString, Window};
use zeroize::Zeroize as _;

use crate::features::ZzClawTermApp;
use crate::features::connections::state::import::ConnectionImportSourceReport;
use crate::features::connections::state::import_wizard::{ImportWizard, WizardSlot};
use crate::features::runtime_jobs::await_blocking_job;
use crate::models::ConnectionImportSource;

/// Masked fields of step 1, read only when parsing starts.
const MASTER_PASSWORD_ID: &str = "import-wizard.master-password";

/// A parsed import with both duplicate plans ready for the wizard.
struct WizardSeed {
    incomplete: usize,
    report: Option<ConnectionImportSourceReport>,
    prepared: PreparedSessionImport,
    catalog: WizardCatalogPlan,
}

struct WizardCatalogPlan {
    plan: ImportPlan,
    credentials: CredentialPlan,
    expected: CatalogFingerprint,
    /// Name and username of every credential already stored, so the credential
    /// step can say which imported ones are duplicates. Credentials are written
    /// outside the plan, so this comparison happens here instead.
    existing_credentials: Vec<(String, String)>,
}

struct PreparedConnectionImport {
    prepared: PreparedSessionImport,
    report: Option<ConnectionImportSourceReport>,
    /// Accounts whose encrypted payload could not be read. A wrong master
    /// password silently degrades every session that references them, so the
    /// wizard must treat this as a rejected password instead of importing
    /// sessions with substituted credentials.
    unreadable_accounts: usize,
}

/// Everything the background parse needs, captured before it starts so the
/// wizard state stays untouched while the job runs.
struct WizardParseRequest {
    source: ConnectionImportSource,
    path: Option<PathBuf>,
    passwords_path: Option<PathBuf>,
    master_password: Option<SecretString>,
    skip_encrypted_credentials: bool,
}

enum WizardParseOutcome {
    Ready(Box<WizardSeed>),
    Failed {
        /// The source answered "wrong or missing password" rather than "bad file".
        password_rejected: bool,
        error: String,
    },
}

impl ConnectionImportSource {
    pub(in crate::features) fn prompt_label(self) -> Cow<'static, str> {
        match self {
            Self::ZzClawTermBackup => t!("pathPicker.encryptedSnapshot"),
            Self::Xshell => t!("pathPicker.importXshell"),
            Self::MobaXterm => t!("savedConnections.mobaxtermSessionFilePrompt"),
            Self::WindTerm => t!("pathPicker.importWindTerm"),
            Self::SecureCrt => t!("pathPicker.importSecureCrt"),
            Self::FinalShell => t!("pathPicker.importFinalShell"),
            Self::Termius => t!("pathPicker.importTermius"),
            Self::SshConfig => t!("savedConnections.importSshConfigPrompt"),
            Self::Electerm => t!("pathPicker.importElecterm"),
            Self::ZzClawTermJson => t!("pathPicker.importSessionsJson"),
        }
    }

    /// Program name only, for source tiles and the step-1 detail header.
    pub(in crate::features) fn display_name(self) -> Cow<'static, str> {
        match self {
            Self::ZzClawTermBackup => t!("savedConnections.importWizardSourceBackup"),
            Self::Xshell => Cow::Borrowed("Xshell"),
            Self::MobaXterm => Cow::Borrowed("MobaXterm"),
            Self::WindTerm => Cow::Borrowed("WindTerm"),
            Self::SecureCrt => Cow::Borrowed("SecureCRT"),
            Self::FinalShell => Cow::Borrowed("FinalShell"),
            Self::Termius => Cow::Borrowed("Termius"),
            Self::SshConfig => t!("savedConnections.importWizardSourceSshConfig"),
            Self::Electerm => Cow::Borrowed("Electerm"),
            Self::ZzClawTermJson => Cow::Borrowed("ZzClawTerm JSON"),
        }
    }

    pub(in crate::features) fn selecting_status(self) -> Cow<'static, str> {
        match self {
            Self::ZzClawTermBackup => t!("settings.zzclawSelectingSnapshot"),
            Self::Xshell => t!("savedConnections.selectingXshellSessionImportFile"),
            Self::MobaXterm => t!("savedConnections.selectingMobaXtermSessionImportFile"),
            Self::WindTerm => t!("savedConnections.selectingWindTermSessionImportFile"),
            Self::SecureCrt => t!("savedConnections.selectingSecureCRTSessionXML"),
            Self::FinalShell => t!("savedConnections.selectingFinalShellConnDirectory"),
            Self::Termius => t!("savedConnections.selectingTermiusIndexedDBDirectory"),
            Self::SshConfig => t!("savedConnections.importSshConfigSelecting"),
            Self::Electerm => t!("savedConnections.selectingElectermBookmarksJSON"),
            Self::ZzClawTermJson => t!("savedConnections.selectingZzClawTermSessionJSON"),
        }
    }

    pub(in crate::features) fn uses_directory_picker(self) -> bool {
        matches!(self, Self::FinalShell | Self::Termius)
    }
}

impl ZzClawTermApp {
    // ---- step 1 --------------------------------------------------------

    pub(in crate::features) fn import_has_master_password(&self, cx: &gpui::App) -> bool {
        self.existing_text_input(MASTER_PASSWORD_ID)
            .is_some_and(|field| !field.read(cx).value(cx).is_empty())
    }

    /// Whether step 1 holds everything parsing needs.
    pub(in crate::features) fn import_wizard_can_parse(&mut self, _cx: &mut Context<Self>) -> bool {
        self.connection_state
            .import_wizard()
            .is_some_and(|wizard| wizard.can_parse(self.import_has_master_password(_cx)))
    }

    /// Short reason why parsing cannot start yet.
    pub(in crate::features) fn import_wizard_missing_hint(
        &mut self,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        use crate::features::connections::state::import_wizard::MissingRequirement;
        let missing = self
            .connection_state
            .import_wizard()?
            .missing_requirement(self.import_has_master_password(_cx))?;
        Some(match missing {
            MissingRequirement::Source => t!("savedConnections.importWizardNeedSource").to_string(),
            MissingRequirement::SessionPath => {
                t!("savedConnections.importWizardNeedFile").to_string()
            }
            MissingRequirement::MasterPassword => {
                t!("savedConnections.importWizardNeedPassword").to_string()
            }
        })
    }

    /// Pick the file or folder for one slot of step 1.
    pub(in crate::features) fn import_wizard_browse(
        &mut self,
        slot: WizardSlot,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(wizard) = self.connection_state.import_wizard() else {
            return;
        };
        let Some(source) = wizard.draft.source else {
            return;
        };
        let directory = if slot == WizardSlot::Session {
            switch_picks_directory(source)
        } else {
            false
        };
        let operation = wizard.operation();
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: !directory,
            directories: directory,
            multiple: false,
            prompt: Some(SharedString::from(if slot == WizardSlot::Passwords {
                t!("savedConnections.mobaxtermPasswordsFilePrompt").to_string()
            } else {
                source.prompt_label().to_string()
            })),
        });
        self.shell.set_status(source.selecting_status().to_string());
        cx.spawn(async move |this, cx| {
            let picked = receiver.await;
            let Ok(Ok(Some(paths))) = picked else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                if let Some(wizard) = app.connection_state.import_wizard_mut()
                    && wizard.accepts(&operation)
                    && !wizard.is_parsing()
                {
                    wizard.set_slot(slot, path);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Read the draft, hand it to the blocking parser, and put the parsed plans
    /// straight back into the same wizard.
    pub(in crate::features) fn begin_import_wizard_parse(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(draft) = self
            .connection_state
            .import_wizard()
            .map(|wizard| wizard.draft.clone())
        else {
            return;
        };
        let Some(source) = draft.source else {
            return;
        };
        if !self.import_wizard_can_parse(cx) {
            return;
        }
        let Some(wizard) = self.connection_state.import_wizard_mut() else {
            return;
        };
        if !wizard.begin_parse() {
            return;
        }
        let operation = Arc::downgrade(&wizard.operation());

        let master = if draft.uses_master_password() {
            self.import_secret(MASTER_PASSWORD_ID, cx)
        } else {
            None
        };
        let request = WizardParseRequest {
            source,
            path: draft.session_path.clone(),
            passwords_path: draft.passwords_path.clone(),
            master_password: master,
            skip_encrypted_credentials: draft.skip_encrypted_credentials,
        };

        self.shell
            .set_status(t!("savedConnections.importWizardParsing").to_string());
        let store = self.store_blocking_client();
        let scheduler = self.blocking_jobs.clone();

        cx.spawn(async move |this, cx| {
            let ticket = operation.clone();
            let task = scheduler.submit_task("connection-import", move |_| {
                parse_wizard_draft(&store, request, || ticket.upgrade().is_none())
            });
            let outcome = match await_blocking_job(task).await {
                Ok(outcome) => outcome,
                Err(error) => WizardParseOutcome::Failed {
                    password_rejected: false,
                    error,
                },
            };
            let Some(operation) = operation.upgrade() else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                if app
                    .connection_state
                    .import_wizard()
                    .is_some_and(|wizard| wizard.accepts(&operation) && wizard.is_parsing())
                {
                    app.apply_wizard_parse(outcome, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::features) fn cancel_import_wizard_parse(&mut self, cx: &mut Context<Self>) {
        if let Some(wizard) = self.connection_state.import_wizard_mut() {
            wizard.cancel_parse();
        }
        self.shell
            .set_status(t!("savedConnections.importCancelled").to_string());
        cx.notify();
    }

    fn apply_wizard_parse(&mut self, outcome: WizardParseOutcome, cx: &mut Context<Self>) {
        match outcome {
            WizardParseOutcome::Ready(seed) => {
                let WizardSeed {
                    incomplete,
                    report,
                    prepared,
                    catalog:
                        WizardCatalogPlan {
                            plan,
                            credentials,
                            expected,
                            existing_credentials,
                        },
                } = *seed;
                let source = self
                    .connection_state
                    .import_wizard()
                    .and_then(|wizard| wizard.draft.source);
                if let Some(wizard) = self.connection_state.import_wizard_mut() {
                    wizard.attach_parsed(
                        prepared,
                        plan,
                        credentials,
                        expected,
                        existing_credentials,
                        report,
                        incomplete,
                    );
                }
                self.forget_text_inputs("import-wizard.");
                self.connection_state.import_tables = Default::default();
                if source.is_some() {
                    self.shell
                        .set_status(t!("savedConnections.importWizardStepSessions").to_string());
                }
            }
            WizardParseOutcome::Failed {
                password_rejected,
                error,
            } => {
                if let Some(wizard) = self.connection_state.import_wizard_mut() {
                    wizard.fail_parse(error.clone(), password_rejected);
                }
                self.shell.set_status(error);
            }
        }
        cx.notify();
    }

    fn import_secret(&self, id: &str, cx: &mut Context<Self>) -> Option<SecretString> {
        let field = self.existing_text_input(id)?;
        let value = field.read(cx).value(cx).to_string();
        if value.is_empty() {
            return None;
        }
        Some(SecretString::from(value))
    }

    // ---- step 4 --------------------------------------------------------

    /// Recompute the plans against the current catalog, keep every decision the
    /// user already made. A refreshed plan must be reviewed before writing.
    pub(in crate::features) fn import_wizard_retry(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(wizard) = self.connection_state.import_wizard_mut() else {
            return;
        };
        let Some(prepared) = wizard.begin_revalidation() else {
            return;
        };
        let operation = wizard.operation();
        let store = self.store_blocking_client();
        let scheduler = self.blocking_jobs.clone();
        self.shell
            .set_status(t!("savedConnections.importWizardRetrying").to_string());
        cx.spawn(async move |this, cx| {
            let task = scheduler.submit_task("connection-import", move |_| {
                plan_against_catalog(&store, prepared)
            });
            let replanned = await_blocking_job(task).await;
            let _ = this.update(cx, |app, cx| {
                let Some(wizard) = app
                    .connection_state
                    .import_wizard_mut()
                    .filter(|w| w.accepts(&operation) && w.is_parsing())
                else {
                    return;
                };
                match replanned {
                    Ok(Ok(catalog)) => {
                        wizard.revalidate(
                            catalog.plan,
                            catalog.credentials,
                            catalog.expected,
                            catalog.existing_credentials,
                        );
                        app.shell.set_status(
                            t!("savedConnections.importWizardStepSessions").to_string(),
                        );
                    }
                    Ok(Err(error)) | Err(error) => {
                        wizard.fail(error.clone());
                        app.shell.set_status(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Copy the visible result table as TSV.
    pub(in crate::features) fn import_wizard_copy_report(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = self.connection_state.import_wizard_mut() else {
            return;
        };
        let text = import_report_tsv(wizard);
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        let message = t!("savedConnections.importWizardCopied").to_string();
        self.shell.set_status(message.clone());
        // The wizard owns its own feedback: the status bar lives in the main
        // window, which is behind this one while the import is being reviewed.
        if let Some(wizard) = self.connection_state.import_wizard_mut() {
            wizard.set_report_feedback(Some(message));
        }
        cx.notify();
    }

    pub(in crate::features) fn import_wizard_export_report(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = self.connection_state.import_wizard() else {
            return;
        };
        let operation = wizard.operation();
        let picker = cx.prompt_for_new_path(
            self.runtime.config_dir(),
            Some("zzclawterm-import-report.tsv"),
        );
        let scheduler = self.blocking_jobs.clone();
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = picker.await else {
                return;
            };
            let Ok(Some(text)) = this.update(cx, |app, _| {
                app.connection_state
                    .import_wizard_mut()
                    .filter(|w| w.accepts(&operation))
                    .map(import_report_tsv)
            }) else {
                return;
            };
            let task = scheduler.submit_task("connection-import-report", move |_| {
                std::fs::write(&path, text)
                    .map(|()| path)
                    .map_err(|err| err.to_string())
            });
            let result = await_blocking_job(task).await;
            let _ = this.update(cx, |app, cx| {
                let Some(wizard) = app
                    .connection_state
                    .import_wizard_mut()
                    .filter(|w| w.accepts(&operation))
                else {
                    return;
                };
                let message = match result {
                    Ok(Ok(path)) => t!(
                        "savedConnections.importWizardExported",
                        path = path.display().to_string()
                    )
                    .to_string(),
                    Ok(Err(error)) | Err(error) => {
                        t!("savedConnections.importWizardExportFailed", error = error).to_string()
                    }
                };
                wizard.set_report_feedback(Some(message.clone()));
                app.shell.set_status(message);
                cx.notify();
            });
        })
        .detach();
    }

    /// Write everything the wizard collected. One transaction covers sessions,
    /// accounts and keys; progress is polled from the UI while it runs.
    pub(in crate::features) fn submit_import_wizard(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((prepared, plan, credentials, expected)) = self
            .connection_state
            .import_wizard_mut()
            .and_then(|wizard| {
                if !wizard.is_editable()
                    || wizard.step != super::state::import_wizard::WizardStep::Result
                {
                    return None;
                }
                let input = wizard.commit_input()?;
                wizard.begin_commit();
                Some(input)
            })
        else {
            return;
        };
        self.shell
            .set_status(t!("savedConnections.importInProgress").into_owned());
        let progress = Arc::new(Mutex::new(ImportProgress {
            phase: ImportProgressPhase::Preparing,
            done: 0,
            total: prepared.connections.len(),
        }));
        let store = self.store_blocking_client();
        let scheduler = self.blocking_jobs.clone();
        let operation = self
            .connection_state
            .import_wizard()
            .expect("active import")
            .operation();

        {
            let operation = operation.clone();
            let progress = progress.clone();
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(80))
                        .await;
                    let snapshot = progress.lock().map(|slot| *slot).ok();
                    let still_committing = this
                        .update(cx, |app, cx| {
                            let Some(wizard) = app.connection_state.import_wizard_mut() else {
                                return false;
                            };
                            if !wizard.accepts(&operation) || !wizard.is_committing() {
                                return false;
                            }
                            if let Some(snapshot) = snapshot {
                                wizard.apply_progress(snapshot);
                            }
                            cx.notify();
                            true
                        })
                        .unwrap_or(false);
                    if !still_committing {
                        break;
                    }
                }
            })
            .detach();
        }

        cx.spawn(async move |this, cx| {
            let slot = progress.clone();
            let task = scheduler.submit_task("connection-import", move |_| {
                let slot = slot.clone();
                store.request_mutation_fn(StoreDomain::Connections, move |database| {
                    let mut sink = |update: ImportProgress| {
                        if let Ok(mut guard) = slot.lock() {
                            *guard = update;
                        }
                    };
                    database.commit_import_plan(
                        prepared,
                        plan,
                        Some(credentials),
                        Some(expected),
                        &mut sink,
                    )
                })
            });
            let outcome = await_blocking_job(task).await;
            let _ = this.update(cx, |app, cx| {
                if app
                    .connection_state
                    .import_wizard()
                    .is_some_and(|w| w.accepts(&operation) && w.is_committing())
                {
                    app.finish_import_wizard(outcome, cx);
                } else if matches!(outcome, Ok(Ok(_))) {
                    app.refresh_store_from_runtime_and_sync_theme(cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_import_wizard(
        &mut self,
        outcome: Result<Result<ImportCommitReport, zzclawterm_store::StoreClientError>, String>,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            Ok(Ok(report)) => {
                let message = self.connection_state.import_wizard_mut().map(|wizard| {
                    let summary = report.summary;
                    wizard.finish(report);
                    wizard.result_notices =
                        import_result_notices(wizard.report.as_ref(), summary.proxy_downgraded);
                    if wizard.draft.source == Some(ConnectionImportSource::ZzClawTermBackup)
                        && summary.dropped_credentials > 0
                    {
                        wizard.result_notices.push(
                            t!(
                                "savedConnections.importWizardBackupDropped",
                                count = summary.dropped_credentials
                            )
                            .to_string(),
                        );
                    }
                    let (written, ignored, failed) = wizard.result_counts();
                    t!(
                        "savedConnections.importWizardResultSummary",
                        written = written,
                        ignored = ignored,
                        failed = failed
                    )
                    .to_string()
                });
                self.refresh_store_from_runtime_and_sync_theme(cx);
                self.connection_state.expand_all_catalog_groups();
                if let Some(message) = message {
                    self.shell.set_status(message.clone());
                    self.settings.update_store_status(message, true);
                }
            }
            Ok(Err(error)) => {
                let message = if error.category() == "stale_import_plan" {
                    t!("savedConnections.importStalePlan").to_string()
                } else {
                    error.to_string()
                };
                if let Some(wizard) = self.connection_state.import_wizard_mut() {
                    wizard.fail(message.clone());
                }
                self.shell.set_status(message.clone());
                self.settings.update_store_status(message, false);
            }
            Err(error) => {
                if let Some(wizard) = self.connection_state.import_wizard_mut() {
                    wizard.fail(error.clone());
                }
                let message = t!("savedConnections.importFailed", error = error).to_string();
                self.shell.set_status(message.clone());
                self.settings.update_store_status(message, false);
            }
        }
        cx.notify();
    }
}

fn switch_picks_directory(source: ConnectionImportSource) -> bool {
    source.uses_directory_picker()
}

/// Parse one draft on the blocking pool. Passwords are zeroized when the job
/// ends, whether it succeeded or not.
fn parse_wizard_draft(
    store: &StoreBlockingClient,
    request: WizardParseRequest,
    cancelled: impl Fn() -> bool,
) -> WizardParseOutcome {
    let WizardParseRequest {
        source,
        path,
        passwords_path,
        master_password,
        skip_encrypted_credentials,
    } = request;

    if source == ConnectionImportSource::ZzClawTermBackup {
        return parse_backup_draft(store, path.as_deref(), master_password, cancelled);
    }
    let password = master_password.as_deref();
    let password_provided = master_password.is_some();
    let parsed = if source == ConnectionImportSource::WindTerm {
        prepare_windterm_source(path.as_deref(), password).map(|prepared| {
            PreparedConnectionImport {
                prepared: prepared.prepared,
                report: prepared.report,
                unreadable_accounts: prepared.unreadable_accounts,
            }
        })
    } else if source == ConnectionImportSource::MobaXterm {
        path.as_deref()
            .ok_or_else(|| {
                SessionImportError::Config(
                    t!("runtimeStatus.connectionImportPathNotSelected").into_owned(),
                )
            })
            .and_then(|path| {
                prepare_mobaxterm_import(
                    path,
                    SessionImportOptions {
                        mobaxterm_passwords_path: passwords_path.as_deref(),
                        mobaxterm_master_password: password,
                        mobaxterm_skip_encrypted_credentials: skip_encrypted_credentials,
                        ..SessionImportOptions::default()
                    },
                )
            })
            .map(|outcome| PreparedConnectionImport {
                prepared: outcome.prepared,
                report: Some(ConnectionImportSourceReport::Mobaxterm(outcome.report)),
                unreadable_accounts: 0,
            })
    } else {
        prepare_connection_source(source, path.as_deref()).map(|prepared| {
            PreparedConnectionImport {
                prepared,
                report: None,
                unreadable_accounts: 0,
            }
        })
    };
    drop(master_password);

    match parsed {
        Ok(PreparedConnectionImport {
            prepared,
            report,
            unreadable_accounts,
        }) => {
            // A password that decrypts nothing is a wrong password: the parse
            // succeeds, but every linked session falls back to placeholder
            // credentials, which would import silently wrong data. Without a
            // typed password the source simply has no readable credentials, and
            // the existing "missing credentials" warnings stay in charge.
            if password_provided && unreadable_accounts > 0 {
                return WizardParseOutcome::Failed {
                    password_rejected: true,
                    error: t!("savedConnections.importWizardPasswordRejected").to_string(),
                };
            }
            let incomplete = prepared.incomplete_credentials_count();
            match prepare_wizard_seed(store, prepared, report, incomplete) {
                Ok(seed) => WizardParseOutcome::Ready(Box::new(seed)),
                Err(error) => WizardParseOutcome::Failed {
                    password_rejected: false,
                    error,
                },
            }
        }
        Err(SessionImportError::SourceMismatch) => WizardParseOutcome::Failed {
            password_rejected: false,
            error: t!(
                "savedConnections.importWizardSourceMismatch",
                source = source.display_name()
            )
            .to_string(),
        },
        Err(
            SessionImportError::WindTermMasterPasswordRequired
            | SessionImportError::MobaXtermMasterPasswordRequired
            | SessionImportError::MobaXtermCredentialDecryptionFailed,
        ) => WizardParseOutcome::Failed {
            password_rejected: true,
            error: t!("savedConnections.importWizardPasswordRejected").to_string(),
        },
        Err(error) => WizardParseOutcome::Failed {
            password_rejected: false,
            error: error.to_string(),
        },
    }
}

fn parse_backup_draft(
    store: &StoreBlockingClient,
    path: Option<&Path>,
    password: Option<SecretString>,
    cancelled: impl Fn() -> bool,
) -> WizardParseOutcome {
    use zzclawterm_store::{BackupImportError, prepare_backup_import};
    let Some(path) = path.filter(|path| {
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zz"))
            && !path.is_dir()
    }) else {
        return WizardParseOutcome::Failed {
            password_rejected: false,
            error: t!(
                "savedConnections.importWizardSourceMismatch",
                source = ConnectionImportSource::ZzClawTermBackup.display_name()
            )
            .to_string(),
        };
    };
    match prepare_backup_import(path, password.unwrap_or_default(), cancelled) {
        Ok(prepared) => match prepare_wizard_seed(store, prepared, None, 0) {
            Ok(seed) => WizardParseOutcome::Ready(Box::new(seed)),
            Err(error) => WizardParseOutcome::Failed {
                password_rejected: false,
                error,
            },
        },
        Err(error) => WizardParseOutcome::Failed {
            password_rejected: matches!(error, BackupImportError::PasswordRejected),
            error: match error {
                BackupImportError::PasswordRejected => {
                    t!("savedConnections.importWizardBackupRejected")
                }
                BackupImportError::MissingReference => {
                    t!("savedConnections.importWizardBackupMissingReference")
                }
                BackupImportError::Read | BackupImportError::InvalidBackup => {
                    t!("savedConnections.importWizardBackupInvalid")
                }
            }
            .to_string(),
        },
    }
}

/// Plan against the current catalog. Nothing is written until the user confirms
/// in the result step.
fn prepare_wizard_seed(
    store: &StoreBlockingClient,
    prepared: PreparedSessionImport,
    report: Option<ConnectionImportSourceReport>,
    incomplete: usize,
) -> Result<WizardSeed, String> {
    let (catalog, existing_credentials) = store
        .request_fn(StoreDomain::Connections, |database| {
            database.import_preview_catalog()
        })
        .map_err(|error| error.to_string())?;
    Ok(build_wizard_seed(
        prepared,
        report,
        incomplete,
        &catalog,
        existing_credentials,
    ))
}

/// Re-plan an already prepared import, used when the catalog changed under us.
fn plan_against_catalog(
    store: &StoreBlockingClient,
    prepared: PreparedSessionImport,
) -> Result<WizardCatalogPlan, String> {
    let (catalog, names) = store
        .request_fn(StoreDomain::Connections, |database| {
            database.import_preview_catalog()
        })
        .map_err(|error| error.to_string())?;
    Ok(wizard_catalog_plan(&prepared, &catalog, names))
}

fn wizard_catalog_plan(
    prepared: &PreparedSessionImport,
    catalog: &ImportCatalog,
    existing_credentials: Vec<(String, String)>,
) -> WizardCatalogPlan {
    WizardCatalogPlan {
        plan: plan_import(prepared, catalog),
        credentials: plan_credentials(prepared, catalog),
        expected: catalog.fingerprint(),
        existing_credentials,
    }
}

fn build_wizard_seed(
    prepared: PreparedSessionImport,
    report: Option<ConnectionImportSourceReport>,
    incomplete: usize,
    catalog: &ImportCatalog,
    existing_credentials: Vec<(String, String)>,
) -> WizardSeed {
    WizardSeed {
        incomplete,
        report,
        catalog: wizard_catalog_plan(&prepared, catalog, existing_credentials),
        prepared,
    }
}

// Imported names must stay in one text cell, even in spreadsheet viewers.
fn report_field(text: &str) -> String {
    let mut field = text.replace(['\r', '\n', '\t'], " ");
    if field.trim_start().starts_with(['=', '+', '-', '@']) {
        field.insert(0, '\'');
    }
    field
}

/// Rows of the result step as tab-separated text, for copying and export.
fn import_report_tsv(wizard: &mut ImportWizard) -> String {
    let mut out = String::from("kind\tname\toutcome\treason\n");
    for row in wizard.result_view_rows() {
        let kind = match row.target {
            ImportOutcomeTarget::Connection => "session",
            ImportOutcomeTarget::Account => "account",
            ImportOutcomeTarget::SshKey => "ssh-key",
            ImportOutcomeTarget::Autofill => "autofill",
        };
        let outcome = match row.outcome {
            crate::features::connections::state::import_wizard::WizardOutcomeKind::Written => {
                "written"
            }
            crate::features::connections::state::import_wizard::WizardOutcomeKind::Ignored => {
                "ignored"
            }
            crate::features::connections::state::import_wizard::WizardOutcomeKind::Failed => {
                "failed"
            }
        };
        out.push_str(&format!(
            "{kind}\t{}\t{outcome}\t{}\n",
            report_field(&row.name),
            report_field(&import_reason_text(&row.reason))
        ));
    }
    out
}

/// Reason column of the exported report, in the user's language.
fn import_reason_text(
    reason: &crate::features::connections::state::import_wizard::WizardResultReason,
) -> String {
    use crate::features::connections::state::import_wizard::WizardResultReason;
    match reason {
        WizardResultReason::None => String::new(),
        WizardResultReason::UserSkipped => {
            t!("savedConnections.importWizardReasonSkipped").to_string()
        }
        WizardResultReason::DuplicateUnconfirmed => {
            t!("savedConnections.importWizardReasonUnconfirmed").to_string()
        }
        WizardResultReason::ReusedExisting => {
            t!("savedConnections.importWizardReasonReused").to_string()
        }
        WizardResultReason::ParsingNotice(kind) => connection_import_notice_reason(*kind),
        WizardResultReason::Failed(message) => message.clone(),
    }
}

/// Only aggregate source diagnostics belong above the result rows. Parser
/// notices are already individual rows and may contain user-provided names.
fn import_result_notices(
    report: Option<&ConnectionImportSourceReport>,
    proxy_downgraded: usize,
) -> Vec<String> {
    let mut notice_messages = Vec::new();
    if let Some(ConnectionImportSourceReport::Mobaxterm(report)) = report {
        notice_messages.push(
            t!(
                "savedConnections.mobaxtermLinkedCredentials",
                count = report.linked_credentials
            )
            .to_string(),
        );
        notice_messages.extend(report.diagnostics.iter().filter(|d| d.count > 0).map(
            |diagnostic| {
                let key = match diagnostic.kind {
                    MobaXtermCredentialDiagnosticKind::RegistryOnly => {
                        "savedConnections.mobaxtermRegistryOnly"
                    }
                    MobaXtermCredentialDiagnosticKind::SkippedEncrypted => {
                        "savedConnections.mobaxtermSkippedEncrypted"
                    }
                    MobaXtermCredentialDiagnosticKind::Undecryptable => {
                        "savedConnections.mobaxtermUndecryptable"
                    }
                    MobaXtermCredentialDiagnosticKind::MissingReference => {
                        "savedConnections.mobaxtermMissingReference"
                    }
                    MobaXtermCredentialDiagnosticKind::AmbiguousMatch => {
                        "savedConnections.mobaxtermAmbiguousMatch"
                    }
                    MobaXtermCredentialDiagnosticKind::Unmatched => {
                        "savedConnections.mobaxtermUnmatched"
                    }
                };
                t!(key, count = diagnostic.count).to_string()
            },
        ));
    }
    if proxy_downgraded > 0 {
        notice_messages.push(
            t!(
                "savedConnections.importProxyDowngraded",
                count = proxy_downgraded
            )
            .to_string(),
        );
    }
    if let Some(ConnectionImportSourceReport::Windterm(report)) = report {
        use zzclawterm_core::{WindtermOneKeyConfigState, WindtermUnlinkedReason};
        let mut skipped = 0;
        let mut unsupported = 0;
        for session in &report.unlinked_sessions {
            match session.reason {
                WindtermUnlinkedReason::SkippedByUser => skipped += 1,
                WindtermUnlinkedReason::UnsupportedType => unsupported += 1,
                WindtermUnlinkedReason::MissingDefinition => {}
            }
        }
        for (count, key) in [
            (
                report.missing_one_keys.len(),
                "savedConnections.windtermMissingOneKeySummary",
            ),
            (
                skipped,
                "savedConnections.windtermImportReportSkippedAccounts",
            ),
            (
                unsupported,
                "savedConnections.windtermImportReportUnsupported",
            ),
            (
                report.unsupported_one_key_count,
                "savedConnections.windtermAccountsUnsupportedTypes",
            ),
            (
                report.invalid_one_key_count,
                "savedConnections.windtermAccountsInvalidEntries",
            ),
            (
                report.duplicate_one_key_uuid_count,
                "savedConnections.windtermAccountsDuplicateUuids",
            ),
        ] {
            if count > 0 {
                notice_messages.push(t!(key, count = count).to_string());
            }
        }
        match report.one_key_state {
            WindtermOneKeyConfigState::Absent => notice_messages
                .push(t!("savedConnections.windtermOneKeysConfigMissing").to_string()),
            WindtermOneKeyConfigState::Unreadable => notice_messages
                .push(t!("savedConnections.windtermOneKeysConfigUnreadable").to_string()),
            WindtermOneKeyConfigState::Readable => {}
        }
    }
    notice_messages
}

pub(in crate::features) fn connection_import_notice_reason(
    kind: SessionImportNoticeKind,
) -> String {
    match kind {
        SessionImportNoticeKind::SkippedUnsupportedType => {
            t!("savedConnections.importNoticeUnsupportedType").to_string()
        }
        SessionImportNoticeKind::SkippedMalformedEntry => {
            t!("savedConnections.importNoticeMalformedEntry").to_string()
        }
        SessionImportNoticeKind::SkippedMissingEndpoint => {
            t!("savedConnections.importNoticeMissingEndpoint").to_string()
        }
        SessionImportNoticeKind::SkippedMissingSerialPort => {
            t!("savedConnections.importNoticeMissingSerialPort").to_string()
        }
        SessionImportNoticeKind::SerialSettingsDefaulted => {
            t!("savedConnections.importNoticeSerialDefaults").to_string()
        }
        SessionImportNoticeKind::VncSettingsDefaulted => {
            t!("savedConnections.importNoticeVncDefaults").to_string()
        }
    }
}

fn prepare_windterm_source(
    path: Option<&Path>,
    master_password: Option<&str>,
) -> Result<PreparedConnectionImport, SessionImportError> {
    let path = path.ok_or_else(|| {
        SessionImportError::Config(t!("runtimeStatus.connectionImportPathNotSelected").into_owned())
    })?;
    let preview = prepare_windterm_preview(path, master_password)?;
    // Referenced OneKey accounts are already folded into the prepared sessions
    // by the parser, so the wizard edits accounts through the credential plan.
    let unreadable_accounts = preview.unreadable_account_count;
    let report = ConnectionImportSourceReport::Windterm(preview.report());
    Ok(PreparedConnectionImport {
        prepared: preview.prepared,
        report: Some(report),
        unreadable_accounts,
    })
}

fn prepare_connection_source(
    source: ConnectionImportSource,
    path: Option<&Path>,
) -> Result<zzclawterm_core::PreparedSessionImport, SessionImportError> {
    match source {
        ConnectionImportSource::Termius => {
            let mut local_key =
                load_termius_local_key_secret().map_err(SessionImportError::Config)?;
            let result = zzclawterm_core::prepare_termius_session_import(path, &local_key);
            local_key.zeroize();
            result
        }
        ConnectionImportSource::SshConfig => {
            let path = path.ok_or_else(|| {
                SessionImportError::Config(
                    t!("savedConnections.importSshConfigPathMissing").to_string(),
                )
            })?;
            zzclawterm_core::prepare_ssh_config_import(path)
        }
        _ => {
            let path = path.ok_or_else(|| {
                SessionImportError::Config(
                    rust_i18n::t!("runtimeStatus.connectionImportPathNotSelected").into_owned(),
                )
            })?;
            // Only the selected source may parse the file. In particular, a
            // misplaced .ini must not invoke another vendor's credential loader.
            let has_extension = |ext: &str| {
                path.extension()
                    .is_some_and(|value| value.eq_ignore_ascii_case(ext))
            };
            match source {
                ConnectionImportSource::FinalShell if path.is_dir() => prepare_session_import(path),
                _ if path.is_dir() => Err(SessionImportError::SourceMismatch),
                ConnectionImportSource::Xshell if has_extension("xts") => {
                    prepare_session_import(path)
                }
                ConnectionImportSource::SecureCrt if has_extension("xml") => {
                    prepare_session_import(path)
                }
                ConnectionImportSource::Electerm if has_extension("json") => {
                    prepare_json_session_import(path, JsonSessionSource::Electerm)
                }
                ConnectionImportSource::ZzClawTermJson if has_extension("json") => {
                    prepare_json_session_import(path, JsonSessionSource::ZzClawTerm)
                }
                _ => Err(SessionImportError::SourceMismatch),
            }
        }
    }
}

fn load_termius_local_key_secret() -> Result<Vec<u8>, String> {
    let mut errors = Vec::new();

    #[cfg(target_os = "windows")]
    {
        match keyring::Entry::new_with_target("Termius/localKey", "Termius", "localKey")
            .and_then(|entry| entry.get_secret())
        {
            Ok(secret) => return Ok(secret),
            Err(error) => errors.push(format!(
                "target=Termius/localKey service=Termius user=localKey: {error}"
            )),
        }
    }

    for (service, user) in [("Termius/localKey", "localKey"), ("Termius", "localKey")] {
        match keyring::Entry::new(service, user).and_then(|entry| entry.get_secret()) {
            Ok(secret) => return Ok(secret),
            Err(error) => errors.push(format!("{service}/{user}: {error}")),
        }
    }

    Err(rust_i18n::t!(
        "runtimeStatus.cannotReadTermiusLocalKey",
        attempts = errors.join(", ")
    )
    .into_owned())
}

#[cfg(test)]
mod tests {
    use super::ConnectionImportSource;

    #[test]
    fn source_notices_include_proxy_fallback_and_only_aggregate_counts() {
        use super::{ConnectionImportSourceReport, import_result_notices};
        use zzclawterm_core::session_import::mobaxterm::{
            MobaXtermCredentialDiagnostic, MobaXtermCredentialDiagnosticKind, MobaXtermImportReport,
        };
        let source = ConnectionImportSourceReport::Mobaxterm(MobaXtermImportReport {
            linked_credentials: 12,
            diagnostics: vec![MobaXtermCredentialDiagnostic {
                kind: MobaXtermCredentialDiagnosticKind::MissingReference,
                count: 23,
            }],
        });
        let notices = import_result_notices(Some(&source), 34);
        assert_eq!(notices.len(), 3);
        for (message, count) in notices.iter().zip(["12", "23", "34"]) {
            assert!(message.contains(count));
        }
        assert!(import_result_notices(None, 0).is_empty());
        let source =
            ConnectionImportSourceReport::Windterm(zzclawterm_core::WindtermImportReport {
                invalid_one_key_count: 45,
                ..Default::default()
            });
        let notices = import_result_notices(Some(&source), 0);
        assert_eq!(notices.len(), 2);
        assert!(notices[0].contains("45"));
    }

    #[test]
    fn report_exports_only_visible_rows_and_keeps_imported_names_in_one_cell() {
        use super::import_report_tsv;
        use crate::features::connections::state::import_wizard::{ImportWizard, WizardOutcomeKind};
        use zzclawterm_store::{
            ImportCommitReport, ImportOutcome, ImportOutcomeResult, ImportOutcomeTarget,
        };
        let mut wizard = ImportWizard::draft();
        wizard.finish(ImportCommitReport {
            outcomes: vec![
                ImportOutcome {
                    index: 0,
                    target: ImportOutcomeTarget::Autofill,
                    name: "=test\trow\nname".into(),
                    result: ImportOutcomeResult::Created { id: "new".into() },
                },
                ImportOutcome {
                    index: 1,
                    target: ImportOutcomeTarget::Autofill,
                    name: "duplicate".into(),
                    result: ImportOutcomeResult::Reused { id: "new".into() },
                },
            ],
            ..Default::default()
        });
        assert_eq!(wizard.result_counts(), (1, 1, 0));
        assert_eq!(wizard.result_bucket_counts()[2], (1, 1, 0));
        wizard.set_result_outcome(
            crate::features::connections::state::import_wizard::ResultBucket::Credentials,
            WizardOutcomeKind::Written,
        );
        let text = import_report_tsv(&mut wizard);
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("autofill\t'=test row name\twritten\t"));
        assert!(!text.contains("duplicate"));
    }

    #[test]
    fn a_mismatched_extension_never_falls_back_to_another_source() {
        use super::{SessionImportError, prepare_connection_source};
        use std::path::Path;
        for source in [
            ConnectionImportSource::SecureCrt,
            ConnectionImportSource::FinalShell,
            ConnectionImportSource::Xshell,
            ConnectionImportSource::Electerm,
            ConnectionImportSource::ZzClawTermJson,
        ] {
            assert!(matches!(
                prepare_connection_source(source, Some(Path::new("wrong-source.ini"))),
                Err(SessionImportError::SourceMismatch)
            ));
        }
    }

    #[test]
    fn connection_import_sources_choose_expected_picker_kind() {
        assert!(!ConnectionImportSource::Xshell.uses_directory_picker());
        assert!(!ConnectionImportSource::SecureCrt.uses_directory_picker());
        assert!(!ConnectionImportSource::Electerm.uses_directory_picker());
        assert!(!ConnectionImportSource::SshConfig.uses_directory_picker());
        assert!(ConnectionImportSource::FinalShell.uses_directory_picker());
        assert!(ConnectionImportSource::Termius.uses_directory_picker());
        assert_eq!(
            ConnectionImportSource::Termius.prompt_label(),
            "Import Termius IndexedDB directory"
        );
    }
}
