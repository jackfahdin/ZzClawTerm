use super::append_retained_backup_warning;
use super::effects::{TransferEventContext, TransferEventEffects, ZmodemUploadStart};
use crate::features::ZzClawTermApp;
use crate::features::shell::status::shell_status;
use crate::features::transfers::transfer_widgets::{format_file_size, format_transfer_progress};
use crate::models::{
    TransferBrowserChildrenMenuStatus, TransferBrowserPathMenuKind, TransferBrowserPathMenuState,
    TransferJobEvent, TransferJobKind, TransferJobOutput, TransferJobResult, TransferJobState,
    TransferJobStatus,
};
use gpui::{Context, Window};
use rust_i18n::t;
use zzclawterm_files::sftp::SFTP_TRANSFER_CANCELLED;
use zzclawterm_files::sftp_transfer_types::SftpTransferProgress;

impl ZzClawTermApp {
    pub(super) fn apply_transfer_jobs_event(
        &mut self,
        event: TransferJobEvent,
        job: &mut TransferJobState,
        context: TransferEventContext<'_>,
        effects: &mut TransferEventEffects,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        let event_id = context.event_id;
        let job_session_id = context.job_session_id;
        match event {
            TransferJobEvent::DragExportOpened { .. } => {
                unreachable!()
            }
            TransferJobEvent::Started { detail } => {
                job.status = TransferJobStatus::Running;
                job.detail = detail;
                job.progress = None;
                job.speed.reset();
                job.summary = None;
            }
            TransferJobEvent::Progress(progress) => {
                if job.status == TransferJobStatus::Running {
                    job.detail = format_transfer_progress(&progress);
                }
                job.update_progress(progress);
            }
            TransferJobEvent::Finished(Ok(TransferJobOutput::Summary(summary))) => {
                job.status = if summary.skipped {
                    TransferJobStatus::Cancelled
                } else {
                    TransferJobStatus::Completed
                };
                job.detail = if summary.skipped {
                    rust_i18n::t!("transferDetail.cancelledDuplicateSkipped").into_owned()
                } else if matches!(job.kind, TransferJobKind::DragExport { .. }) {
                    t!(
                        "fileExplorer.exportProvided",
                        size = format_file_size(Some(summary.bytes))
                    )
                    .to_string()
                } else {
                    t!(
                        "transferDetail.transferred",
                        transferred = format_file_size(Some(summary.bytes))
                    )
                    .into_owned()
                };
                job.entries.clear();
                job.progress = Some(SftpTransferProgress {
                    phase: None,
                    remote_path: summary.remote_path.clone(),
                    local_path: summary.local_path.clone(),
                    bytes_transferred: summary.bytes,
                    total_bytes: Some(summary.bytes),
                    item_count_completed: job.progress.as_ref().and_then(|progress| {
                        if matches!(job.kind, TransferJobKind::DragExport { .. }) {
                            progress.item_count_completed
                        } else {
                            progress.item_count_total
                        }
                    }),
                    item_count_total: job
                        .progress
                        .as_ref()
                        .and_then(|progress| progress.item_count_total),
                });
                job.summary = Some(summary);
                self.shell
                    .set_status(if job.status == TransferJobStatus::Cancelled {
                        rust_i18n::t!(
                            "fileTransfer.status.remoteTransferCancelled",
                            arg0 = job.detail
                        )
                        .into_owned()
                    } else {
                        rust_i18n::t!(
                            "fileTransfer.status.remoteTransferCompleted",
                            arg0 = job.detail
                        )
                        .into_owned()
                    });
                job.control = None;
            }
            TransferJobEvent::Finished(Ok(TransferJobOutput::ZmodemProbeReady {
                session_id,
                files,
                probe_skipped,
                overwrite,
            })) => {
                job.status = TransferJobStatus::Completed;
                job.detail = if probe_skipped {
                    rust_i18n::t!(
                        "transferDetail.zmodemProbeSkippedUploadingFileS",
                        value = files.len()
                    )
                    .into_owned()
                } else {
                    rust_i18n::t!(
                        "transferDetail.zmodemProbeReadyUploadingFileS",
                        value = files.len()
                    )
                    .into_owned()
                };
                job.entries.clear();
                job.summary = None;
                job.progress = None;
                job.control = None;
                self.shell.set_status(job.detail.clone());
                if files.is_empty() {
                    self.shell.set_operation(shell_status!(
                        "fileTransfer.status.zmodemUploadCancelledAllConflictingFilesSkipped",
                        Attention
                    ));
                } else {
                    effects.zmodem_upload_after_probe = Some(ZmodemUploadStart {
                        session_id,
                        files,
                        overwrite,
                    });
                }
            }
            TransferJobEvent::SourceType(_)
            | TransferJobEvent::FileFinished(_)
            | TransferJobEvent::FileRefreshFailed(_) => {
                unreachable!("file errors are localized at event entry")
            }
            TransferJobEvent::Finished(Err(error)) => {
                if matches!(
                    &job.kind,
                    TransferJobKind::InitialDirectory
                        | TransferJobKind::ListDir { .. }
                        | TransferJobKind::SyncCwd { .. }
                ) {
                    effects.browser_navigation_rollback = self
                        .transfer
                        .browser
                        .pending_navigations
                        .remove(event_id)
                        .map(|snapshot| (snapshot, error.clone()));
                }
                let browser_load_failed = matches!(
                    &job.kind,
                    TransferJobKind::InitialDirectory
                        | TransferJobKind::ListDir { .. }
                        | TransferJobKind::SyncCwd { .. }
                );
                if matches!(job.kind, TransferJobKind::ResolveHome) {
                    self.transfer.browser.home_dir_pending = false;
                }
                let property_remote_path = match &job.kind {
                    TransferJobKind::LoadProperties { remote_path }
                    | TransferJobKind::UpdateProperties { remote_path, .. }
                    | TransferJobKind::LoadEditor { remote_path, .. }
                    | TransferJobKind::SaveEditor { remote_path, .. }
                    | TransferJobKind::OpenExternal { remote_path, .. }
                    | TransferJobKind::AiFileAction { remote_path, .. } => {
                        Some(remote_path.clone())
                    }
                    _ => None,
                };
                if let TransferJobKind::ListChildren { remote_path } = &job.kind
                    && job_session_id.as_deref() == self.session.active_id()
                    && let Some(TransferBrowserPathMenuState {
                        session_id,
                        kind:
                            TransferBrowserPathMenuKind::Children {
                                path,
                                request_id,
                                status,
                                ..
                            },
                        ..
                    }) = self.transfer.browser.path_menu.as_mut()
                    && *session_id == *job_session_id
                    && path == remote_path
                    && request_id.as_deref() == Some(event_id.as_str())
                {
                    *request_id = None;
                    *status = TransferBrowserChildrenMenuStatus::Error(error.clone());
                }
                if error.contains(SFTP_TRANSFER_CANCELLED) {
                    job.status = TransferJobStatus::Cancelled;
                    job.detail = rust_i18n::t!("fileTransfer.cancelled").into_owned();
                    self.shell.set_operation(shell_status!(
                        "fileTransfer.status.remoteTransferCancelled",
                        Ready,
                        arg0 = job.id
                    ));
                } else {
                    job.status = TransferJobStatus::Failed;
                    job.detail = error.clone();
                    self.shell.set_operation(shell_status!(
                        "fileTransfer.status.remoteTransferFailedError",
                        Attention,
                        error = error
                    ));
                }
                if browser_load_failed {
                    self.transfer.browser.loading = false;
                    self.transfer.browser.error = self
                        .transfer
                        .browser
                        .entries
                        .is_empty()
                        .then_some(error.clone());
                }
                if let Some(remote_path) = property_remote_path.as_ref() {
                    self.transfer.fail_properties_operation(
                        job_session_id.as_deref(),
                        remote_path,
                        error.clone(),
                    );
                }
                match &job.kind {
                    TransferJobKind::LoadEditor {
                        tab_id, generation, ..
                    }
                    | TransferJobKind::SaveEditor {
                        tab_id, generation, ..
                    } => {
                        self.transfer
                            .fail_editor_operation_tab(tab_id, *generation, error);
                    }
                    TransferJobKind::LoadPreview {
                        tab_id, generation, ..
                    } => {
                        effects.notify_document_windows =
                            self.transfer.fail_preview_tab(tab_id, *generation, error);
                    }
                    TransferJobKind::RasterizePdfPage {
                        tab_id,
                        generation,
                        page_index,
                        ..
                    } => {
                        // As for a rasterizer error, release the pending slot without a redraw.
                        self.transfer
                            .fail_pdf_page(tab_id, *generation, *page_index);
                    }
                    _ => {}
                }
                job.summary = None;
                job.control = None;
            }
            _ => unreachable!("event routed to the wrong transfer domain"),
        }
    }
}
impl ZzClawTermApp {
    pub(super) fn apply_file_operation_event(
        &mut self,
        event: TransferJobResult,
        job_index: usize,
        mut job: TransferJobState,
        cx: &mut Context<Self>,
    ) -> bool {
        let cancelled_without_running = job.status == TransferJobStatus::Cancelling
            && job.control.is_none()
            && matches!(&event.event, TransferJobEvent::Finished(Err(error)) if error == SFTP_TRANSFER_CANCELLED);
        let finished = matches!(event.event, TransferJobEvent::Finished(_));
        match event.event {
            TransferJobEvent::Started { detail } => job.detail = detail,
            TransferJobEvent::Progress(progress) => {
                if job.status == TransferJobStatus::Running {
                    job.detail = format_transfer_progress(&progress);
                }
                job.speed
                    .record(progress.bytes_transferred, std::time::Instant::now());
                job.progress = Some(progress);
            }
            TransferJobEvent::Finished(result) => {
                job.control = None;
                match result {
                    Ok(output) => {
                        job.status = TransferJobStatus::Completed;
                        job.detail = t!("fileTransfer.completed").to_string();
                        if let TransferJobOutput::Summary(summary) = &output {
                            if summary.skipped {
                                job.detail = t!("fileManager.skipped").to_string();
                            }
                            job.summary = Some(summary.clone());
                        }
                        if let TransferJobOutput::Sent {
                            bytes,
                            target_path,
                            retained_backups,
                            ..
                        } = output
                        {
                            let local_target = self.transfer.file_operation(&event.id).is_some_and(|operation| {
                                    operation.endpoints().1.kind() == zzclawterm_files::file_browser::FileBrowserBackendKind::Local
                                });
                            if let TransferJobKind::SendTo {
                                target_path: recorded,
                                ..
                            } = &mut job.kind
                            {
                                *recorded = target_path.clone();
                            }
                            job.summary =
                                Some(zzclawterm_files::sftp_transfer_types::SftpTransferSummary {
                                    retained_backups,
                                    local_path: if local_target {
                                        std::path::PathBuf::from(&target_path)
                                    } else {
                                        Default::default()
                                    },
                                    remote_path: target_path,
                                    bytes,
                                    skipped: false,
                                });
                        }
                    }
                    Err(error) => {
                        job.status = if error == SFTP_TRANSFER_CANCELLED {
                            TransferJobStatus::Cancelled
                        } else {
                            TransferJobStatus::Failed
                        };
                        job.detail = if job.status == TransferJobStatus::Cancelled {
                            t!("fileTransfer.cancelled").into_owned()
                        } else {
                            error
                        };
                        if job.status == TransferJobStatus::Failed {
                            self.notify_background_operation(
                                "file-operation-error",
                                zzclawterm_ui::notification::ZzClawNotificationKind::Error,
                                t!("common.operationFailed").to_string(),
                                cx,
                            );
                        }
                    }
                }
            }
            _ => {}
        }
        if finished {
            if append_retained_backup_warning(&mut job) {
                self.shell.set_error(job.detail.clone());
            }
            self.transfer.settle_cut_job(
                &event.id,
                job.status == TransferJobStatus::Completed
                    && !job.summary.as_ref().is_some_and(|summary| summary.skipped),
            );
        }
        self.transfer
            .restore_transfer_job_after_event((job_index, job));
        if finished {
            if cancelled_without_running {
                // No filesystem or network operation ran, so there is no
                // directory change to refresh after a queued cancellation.
                self.release_unreferenced_hidden_sessions(cx);
            } else {
                self.finish_file_operation(&event.id, cx);
            }
        }
        true
    }
}
