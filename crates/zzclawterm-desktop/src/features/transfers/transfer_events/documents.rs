use super::effects::{TransferEventContext, TransferEventEffects};
use super::transfer_event_remote_parent_path;
use crate::features::ZzClawTermApp;
use crate::features::formatting::format_permissions_octal;
use crate::features::shell::status::shell_status;
use crate::features::transfers::state::TransferEditorSaveOutcome;
use crate::models::{
    AiPreparedRequest, NavItem, TransferJobEvent, TransferJobOutput, TransferJobState,
    TransferJobStatus,
};
use gpui::{Context, Window};
use rust_i18n::t;
use std::sync::Arc;
use zzclawterm_core::AiAction;
use zzclawterm_ui::ZzClawDialogWindowExt as _;

impl ZzClawTermApp {
    pub(super) fn apply_transfer_documents_event(
        &mut self,
        event: TransferJobEvent,
        job: &mut TransferJobState,
        context: TransferEventContext<'_>,
        effects: &mut TransferEventEffects,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let job_session_id = context.job_session_id;
        match event {
            TransferJobEvent::Finished(Ok(TransferJobOutput::PropertiesLoaded {
                remote_path,
                properties,
            })) => {
                job.status = TransferJobStatus::Completed;
                job.detail = rust_i18n::t!(
                    "transferDetail.loadedPropertiesFor",
                    remote_path = remote_path
                )
                .into_owned();
                job.summary = None;
                job.progress = None;
                job.control = None;
                let mode_value = properties
                    .permissions
                    .map(format_permissions_octal)
                    .unwrap_or_else(|| "0644".to_string());
                let owner_value = if properties.owner.is_empty() {
                    properties
                        .uid
                        .map(|uid| uid.to_string())
                        .unwrap_or_default()
                } else {
                    properties.owner.clone()
                };
                let group_value = if properties.group.is_empty() {
                    properties
                        .gid
                        .map(|gid| gid.to_string())
                        .unwrap_or_default()
                } else {
                    properties.group.clone()
                };
                effects.sync_properties_inputs = self.transfer.complete_properties_load(
                    job_session_id.as_deref(),
                    &remote_path,
                    properties,
                    mode_value,
                    owner_value,
                    group_value,
                );
                self.transfer.browser.status = rust_i18n::t!(
                    "fileTransfer.status.propertiesLoadedForRemotePath",
                    remote_path = remote_path
                )
                .into_owned();
                self.shell.set_operation(shell_status!(
                    "fileTransfer.status.remotePropertiesLoadedRemotePath",
                    Ready,
                    remote_path = remote_path
                ));
            }
            TransferJobEvent::Finished(Ok(TransferJobOutput::PropertiesUpdated {
                remote_path,
                parent_path,
                properties,
                entries,
            })) => {
                let entry_count = entries.len();
                job.status = TransferJobStatus::Completed;
                job.detail = rust_i18n::t!(
                    "transferDetail.updatedPropertiesFor",
                    remote_path = remote_path
                )
                .into_owned();
                self.transfer.browser.path = parent_path.clone();
                self.transfer.browser.entries = Arc::new(entries);
                self.transfer.browser.status =
                    rust_i18n::t!("fileExplorer.totalItems", count = entry_count).into_owned();
                job.summary = None;
                job.progress = None;
                job.control = None;
                self.transfer.browser.selected_remote_path = Some(remote_path.clone());
                self.transfer.browser.selected_remote_paths.clear();
                self.transfer
                    .browser
                    .selected_remote_paths
                    .insert(remote_path.clone());
                self.transfer.set_remote_path(remote_path.clone());
                if self.transfer.complete_properties_update(
                    job_session_id.as_deref(),
                    &remote_path,
                    properties,
                ) {
                    effects.forget_properties_inputs = true;
                    window.close_zzclaw_dialog(cx);
                }
                self.shell.set_operation(shell_status!(
                    "fileTransfer.status.remotePropertiesUpdatedInParentPathRemotePath",
                    Ready,
                    parent_path = parent_path,
                    remote_path = remote_path
                ));
            }
            TransferJobEvent::Finished(Ok(TransferJobOutput::EditorLoaded {
                tab_id,
                remote_path,
                generation,
                file,
            })) => {
                job.status = TransferJobStatus::Completed;
                job.detail =
                    rust_i18n::t!("transferDetail.opened", value = remote_path).into_owned();
                job.summary = None;
                job.progress = None;
                job.control = None;
                self.transfer
                    .complete_encoded_editor_load_tab(&tab_id, generation, file);
                self.transfer.browser.status = rust_i18n::t!(
                    "fileTransfer.status.openedTextFileRemotePath",
                    remote_path = remote_path
                )
                .into_owned();
                self.shell.set_operation(shell_status!(
                    "fileTransfer.status.remoteTextFileOpenedRemotePath",
                    Ready,
                    remote_path = remote_path
                ));
            }
            TransferJobEvent::Finished(Ok(TransferJobOutput::PreviewLoaded {
                tab_id,
                remote_path,
                generation,
                content,
                format,
            })) => {
                job.status = TransferJobStatus::Completed;
                job.detail =
                    rust_i18n::t!("transferDetail.previewedDetail", remote_path = remote_path)
                        .into_owned();
                job.summary = None;
                job.progress = None;
                job.control = None;
                // Generation guard inside: a result for a superseded generation
                // (the user refreshed or closed the tab) is dropped.
                if !self
                    .transfer
                    .complete_encoded_preview_tab(&tab_id, generation, content, format)
                {
                    return;
                }
                effects.notify_document_windows = true;
                self.transfer.browser.status =
                    rust_i18n::t!("transferDetail.previewed", remote_path = remote_path)
                        .into_owned();
                self.shell.set_operation(shell_status!(
                    "fileTransfer.status.remoteFilePreviewReadyRemotePath",
                    Ready,
                    remote_path = remote_path
                ));
            }
            TransferJobEvent::Finished(Ok(TransferJobOutput::PdfPageRendered {
                tab_id,
                generation,
                page_index,
                page,
            })) => {
                job.status = TransferJobStatus::Completed;
                job.detail =
                    rust_i18n::t!("transferDetail.renderedPdfPage", value = page_index + 1)
                        .into_owned();
                job.summary = None;
                job.progress = None;
                job.control = None;
                // Generation guard inside: a page for a superseded generation
                // (refresh/rotate) is discarded rather than cached.
                match page {
                    Ok(page) => {
                        effects.notify_document_windows = self
                            .transfer
                            .complete_pdf_page(&tab_id, generation, page_index, page);
                    }
                    Err(_) => {
                        // A redraw would immediately schedule the failed page again.
                        self.transfer.fail_pdf_page(&tab_id, generation, page_index);
                    }
                }
            }
            TransferJobEvent::Finished(Ok(TransferJobOutput::AiFileActionLoaded {
                remote_path,
                action_id,
                action_name,
                prompt,
                file,
            })) => {
                job.status = TransferJobStatus::Completed;
                job.detail = rust_i18n::t!(
                    "transferDetail.preparedAiActionFor",
                    action_name = action_name,
                    remote_path = remote_path
                )
                .into_owned();
                job.summary = None;
                job.progress = None;
                job.control = None;

                if job_session_id.as_deref() == self.session.active_id() {
                    let mut context = self.ai_terminal_context();
                    context.selected_text = file.content;
                    context.cwd = Some(transfer_event_remote_parent_path(&remote_path));
                    let request = AiPreparedRequest {
                        action: AiAction::CustomFileAction,
                        context,
                        source_label: format!("{action_name} · {remote_path}"),
                    };
                    self.set_ai_prompt_draft(prompt, cx);
                    self.ai.prepare_external_request(
                        request,
                        rust_i18n::t!(
                            "transferDetail.loadedByteSFromForAiAction",
                            value = file.size,
                            remote_path = remote_path,
                            action_name = action_name
                        )
                        .into_owned(),
                        rust_i18n::t!(
                            "transferDetail.aiFileActionReady",
                            action_name = action_name,
                            action_id = action_id
                        )
                        .into_owned(),
                        true,
                    );
                    self.ensure_panel_open(NavItem::AiAssistant, cx);
                    self.transfer.browser.status = rust_i18n::t!(
                        "fileTransfer.status.aiActionReadyForRemotePath",
                        remote_path = remote_path
                    )
                    .into_owned();
                    self.shell.set_operation(shell_status!(
                        "fileTransfer.status.aiAssistantOpenedForRemoteFileRemotePath",
                        Ready,
                        remote_path = remote_path
                    ));
                }
            }
            TransferJobEvent::Finished(Ok(TransferJobOutput::EditorSaved {
                tab_id,
                remote_path,
                generation,
                result,
            })) => {
                job.status = TransferJobStatus::Completed;
                job.detail =
                    rust_i18n::t!("transferDetail.saved", remote_path = remote_path).into_owned();
                job.summary = None;
                job.progress = None;
                job.control = None;
                if let Some(outcome) = self
                    .transfer
                    .complete_editor_save_tab(&tab_id, generation, result)
                {
                    self.shell.set_status(match outcome {
                        TransferEditorSaveOutcome::Saved => rust_i18n::t!(
                            "fileTransfer.status.remoteTextFileSavedRemotePath",
                            remote_path = remote_path
                        )
                        .into_owned(),
                        TransferEditorSaveOutcome::SavedWithWarning(backup_path) => {
                            t!("fileEditor.backupCleanupWarning", path = backup_path).to_string()
                        }
                        TransferEditorSaveOutcome::Conflict => rust_i18n::t!(
                            "fileTransfer.status.remoteTextSaveConflictRemotePath",
                            remote_path = remote_path
                        )
                        .into_owned(),
                        TransferEditorSaveOutcome::SavedAndClosed => rust_i18n::t!(
                            "fileTransfer.status.remoteTextFileSavedAndClosedRemotePath",
                            remote_path = remote_path
                        )
                        .into_owned(),
                    });
                }
                self.transfer.browser.status = rust_i18n::t!(
                    "fileTransfer.status.textEditorSaveFinishedForRemotePath",
                    remote_path = remote_path
                )
                .into_owned();
            }
            _ => unreachable!("event routed to the wrong transfer domain"),
        }
    }
}
