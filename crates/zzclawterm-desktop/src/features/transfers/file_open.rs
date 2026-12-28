use super::file_operations::FileOperationEndpoint;
use crate::features::ZzClawTermApp;
use crate::features::pages::transfers::NATIVE_EDITOR_MAX_BYTES;
use crate::features::runtime_jobs::await_blocking_job;
use gpui::{Context, Window};
use rust_i18n::t;
use zzclawterm_core::remote_preview::{
    PreviewCategory, RemoteFileOpenKind, classify_preview, classify_remote_file_name,
    classify_remote_file_prefix,
};
use zzclawterm_files::file_browser::{
    FileBrowserBackendKind, FileBrowserService, FileTransferEntryError,
};
use zzclawterm_files::sftp::{SftpFileEntry, SftpTransferControl};
use zzclawterm_ui::notification::ZzClawNotificationKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::features) enum FileOpenMode {
    Default,
    Preview,
    Edit,
    System,
}

#[derive(Debug, PartialEq, Eq)]
enum OpenAction {
    Internal,
    External,
    Preview(PreviewCategory),
    System,
    TooLarge(u64),
    MissingEditor,
}

fn resolve_action(
    mode: FileOpenMode,
    kind: RemoteFileOpenKind,
    name: &str,
    size: Option<u64>,
    internal: bool,
    configured: bool,
) -> OpenAction {
    use RemoteFileOpenKind as Kind;
    if mode == FileOpenMode::System {
        return OpenAction::System;
    }
    if mode == FileOpenMode::Preview
        || (mode == FileOpenMode::Default && matches!(kind, Kind::Preview(_)))
    {
        let category = match kind {
            Kind::Preview(category) => category,
            Kind::Edit => match classify_preview(name) {
                PreviewCategory::Unsupported => PreviewCategory::Text,
                other => other,
            },
            Kind::System | Kind::NeedsProbe => PreviewCategory::Unsupported,
        };
        return if category.is_fetchable() && size.is_some_and(|n| n > category.max_bytes()) {
            OpenAction::TooLarge(category.max_bytes())
        } else {
            OpenAction::Preview(category)
        };
    }
    if kind != Kind::Edit {
        return OpenAction::System;
    }
    if !internal && !configured {
        OpenAction::MissingEditor
    } else if size.is_some_and(|n| n > NATIVE_EDITOR_MAX_BYTES) {
        OpenAction::TooLarge(NATIVE_EDITOR_MAX_BYTES)
    } else if internal {
        OpenAction::Internal
    } else {
        OpenAction::External
    }
}

impl ZzClawTermApp {
    pub(in crate::features) fn file_open_error(&mut self, message: String, cx: &mut Context<Self>) {
        self.transfer.set_browser_status(message.clone());
        self.shell.set_error(message.clone());
        self.notify_operation("file-open", ZzClawNotificationKind::Error, message, cx);
        cx.notify();
    }

    pub(in crate::features) fn open_transfer_action(
        &mut self,
        entry: SftpFileEntry,
        mode: FileOpenMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if entry.is_directory() {
            self.open_transfer_browser_entry_directory(entry, window, cx);
            return;
        }
        if let Some(session) = self.session.active_id_owned() {
            self.open_file_for_endpoint(
                FileOperationEndpoint::Session(session),
                entry,
                mode,
                window,
                cx,
            );
        }
    }

    pub(in crate::features) fn open_file_for_endpoint(
        &mut self,
        endpoint: FileOperationEndpoint,
        entry: SftpFileEntry,
        mode: FileOpenMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if entry.is_directory() || self.transfer_entry_link_pending(&entry, endpoint.session_id()) {
            return;
        }
        if matches!(endpoint, FileOperationEndpoint::Mtp(_)) {
            self.file_open_error(
                zzclawterm_android::mtp::ErrorCode::Unsupported.to_string(),
                cx,
            );
            return;
        }
        let service = match self.file_browser_service_for_endpoint(&endpoint) {
            Ok(service) => service,
            Err(error) => {
                self.file_open_error(
                    crate::features::android::labels::file_error_message(&error),
                    cx,
                );
                return;
            }
        };
        let session = endpoint.session_id().map(str::to_owned);
        if service.kind() != FileBrowserBackendKind::Remote {
            match mode {
                FileOpenMode::System => self.open_transfer_system_for_session(entry, session, cx),
                FileOpenMode::Preview => {
                    let category = classify_preview(&entry.name);
                    self.open_transfer_preview_for_session(entry, session, category, window, cx);
                }
                FileOpenMode::Default
                    if self.settings.summary().transfer_editor_type != "internal" =>
                {
                    self.open_transfer_external_for_session(entry, session, cx);
                }
                _ => self.open_transfer_editor_for_session(entry, session, window, cx),
            }
            return;
        }
        let Some(session) = session else { return };
        self.transfer
            .replace_file_probe((session.clone(), entry.identity_key()), None);
        if matches!(mode, FileOpenMode::Default | FileOpenMode::Edit)
            && self.settings.summary().transfer_editor_type == "internal"
            && self.focus_existing_transfer_editor(&entry, Some(&session), cx)
        {
            return;
        }
        let kind = classify_remote_file_name(&entry.name);
        if mode != FileOpenMode::System && kind == RemoteFileOpenKind::NeedsProbe {
            self.probe_remote_file(service, session, entry, mode, window, cx);
        } else {
            self.apply_remote_file_action(session, entry, mode, kind, window, cx);
        }
    }

    fn probe_remote_file(
        &mut self,
        service: FileBrowserService,
        session: String,
        mut entry: SftpFileEntry,
        mode: FileOpenMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let generation = self.file_access_generation(&session);
        let key = (session.clone(), entry.identity_key());
        let control = SftpTransferControl::new();
        self.transfer
            .replace_file_probe(key.clone(), Some(control.clone()));
        let cancel = control.clone();
        let reader = service.clone();
        let path = entry.remote_path();
        let task = self.blocking_jobs.submit_task("file-type-probe", move |_| {
            reader.read_file_prefix_path(&path, &cancel)
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = await_blocking_job(task).await;
            let _ = this.update_in(cx, |app, window, cx| {
                if control.is_cancelled() {
                    return;
                }
                app.transfer.replace_file_probe(key, None);
                // A file-manager pane can be independent of the active terminal.
                if app.file_access_generation(&session) != generation
                    || app.transfer_entry_link_pending(&entry, Some(&session))
                    || !app
                        .file_browser_service_for_session(&session)
                        .is_ok_and(|current| current.same_execution_identity(&service))
                {
                    return;
                }
                let sample = match result {
                    Ok(Ok(sample)) => sample,
                    Ok(Err(error))
                        if matches!(
                            error.downcast_ref::<FileTransferEntryError>(),
                            Some(FileTransferEntryError::SourceChanged)
                        ) =>
                    {
                        app.file_open_error(t!("fileExplorer.probeChanged").into_owned(), cx);
                        return;
                    }
                    _ => {
                        app.file_open_error(t!("fileExplorer.probeFailed").into_owned(), cx);
                        return;
                    }
                };
                if !entry.is_symlink()
                    && (entry.size.is_some_and(|size| size != sample.size)
                        || entry
                            .modified_at
                            .zip(sample.modified_at)
                            .is_some_and(|(a, b)| u64::from(a) != b))
                {
                    app.file_open_error(t!("fileExplorer.probeChanged").into_owned(), cx);
                    return;
                }
                entry.size = Some(sample.size);
                let kind = classify_remote_file_prefix(&entry.name, &sample.prefix);
                app.apply_remote_file_action(session, entry, mode, kind, window, cx);
            });
        })
        .detach();
    }

    fn apply_remote_file_action(
        &mut self,
        session: String,
        entry: SftpFileEntry,
        mode: FileOpenMode,
        kind: RemoteFileOpenKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let settings = self.settings.summary();
        let action = resolve_action(
            mode,
            kind,
            &entry.name,
            entry.size,
            settings.transfer_editor_type == "internal",
            !settings.transfer_default_editor.trim().is_empty(),
        );
        match action {
            OpenAction::Internal => {
                self.open_transfer_editor_direct_for_session(entry, Some(session), window, cx)
            }
            OpenAction::External => {
                self.open_transfer_external_for_session(entry, Some(session), cx)
            }
            OpenAction::Preview(category) => {
                self.open_transfer_preview_for_session(entry, Some(session), category, window, cx)
            }
            OpenAction::System => {
                if mode == FileOpenMode::Edit {
                    self.notify_operation(
                        "file-open",
                        ZzClawNotificationKind::Warning,
                        t!("fileExplorer.nonTextSystem").into_owned(),
                        cx,
                    );
                }
                self.open_transfer_system_for_session(entry, Some(session), cx)
            }
            OpenAction::TooLarge(limit) => self.file_open_error(
                t!("fileExplorer.openTooLarge", mib = limit / (1024 * 1024)).into_owned(),
                cx,
            ),
            OpenAction::MissingEditor => {
                self.file_open_error(t!("fileExplorer.externalEditorRequired").into_owned(), cx)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        FileOpenMode as Mode, NATIVE_EDITOR_MAX_BYTES, OpenAction as Action, resolve_action,
    };
    use zzclawterm_core::remote_preview::{
        PreviewCategory as Category, RemoteFileOpenKind as Kind,
    };

    #[test]
    fn default_and_edit_obey_editor_settings_and_limits() {
        for mode in [Mode::Default, Mode::Edit] {
            let action = |size, internal, configured| {
                resolve_action(mode, Kind::Edit, "file.txt", size, internal, configured)
            };
            assert_eq!(action(None, false, false), Action::MissingEditor);
            assert_eq!(action(None, false, true), Action::External);
            assert_eq!(
                action(Some(NATIVE_EDITOR_MAX_BYTES), true, false),
                Action::Internal
            );
            assert_eq!(
                action(Some(NATIVE_EDITOR_MAX_BYTES + 1), false, true),
                Action::TooLarge(NATIVE_EDITOR_MAX_BYTES)
            );
        }
        assert_eq!(
            resolve_action(
                Mode::System,
                Kind::Edit,
                "file.txt",
                Some(u64::MAX),
                true,
                false
            ),
            Action::System
        );
    }

    #[test]
    fn explicit_preview_never_launches_an_editor_and_preserves_format() {
        for (name, kind, category) in [
            ("unknown", Kind::Edit, Category::Text),
            ("notes.md", Kind::Edit, Category::Markdown),
            ("image.jpg", Kind::Preview(Category::Image), Category::Image),
            ("archive.zip", Kind::System, Category::Unsupported),
        ] {
            assert_eq!(
                resolve_action(Mode::Preview, kind, name, None, false, false),
                Action::Preview(category)
            );
        }
        let limit = Category::Pdf.max_bytes();
        let action = |mode, size| {
            resolve_action(
                mode,
                Kind::Preview(Category::Pdf),
                "info.pdf",
                Some(size),
                false,
                false,
            )
        };
        assert_eq!(action(Mode::Default, limit), Action::Preview(Category::Pdf));
        assert_eq!(action(Mode::Preview, limit + 1), Action::TooLarge(limit));
        assert_eq!(action(Mode::Edit, limit), Action::System);
    }
}
