use super::TransferPathPart;
use crate::features::ZzClawTermApp;
use crate::models::{TransferBrowserContextTarget, TransferPathPromptKind};
use gpui::Context;
use rust_i18n::t;
use zzclawterm_files::sftp::SftpFileEntry;
use zzclawterm_ui::ZzClawMenuItem;

impl ZzClawTermApp {
    fn transfer_context_action_bar(
        &mut self,
        has_target: bool,
        cx: &mut Context<Self>,
    ) -> ZzClawMenuItem {
        use super::context_menu_policy::transfer_action_bar_enabled;

        let selection_count = if has_target {
            self.selected_transfer_entries().len()
        } else {
            0
        };
        let can_paste = self.can_paste_transfer_file_clipboard(cx);
        let [can_cut, can_copy, can_paste, can_rename, can_delete] =
            transfer_action_bar_enabled(selection_count, can_paste);
        ZzClawMenuItem::action_bar([
            ZzClawMenuItem::action(t!("menu.cut"))
                .icon("icons/scissors.svg")
                .disabled(!can_cut)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.capture_transfer_file_clipboard(true, cx);
                })),
            ZzClawMenuItem::action(t!("menu.copy"))
                .icon("icons/copy.svg")
                .disabled(!can_copy)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.capture_transfer_file_clipboard(false, cx);
                })),
            ZzClawMenuItem::action(t!("menu.paste"))
                .icon("icons/menu/paste.svg")
                .disabled(!can_paste)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.paste_transfer_file_clipboard(window, cx);
                })),
            ZzClawMenuItem::action(t!("fileExplorer.cmRename"))
                .icon("icons/edit.svg")
                .disabled(!can_rename)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_transfer_rename_dialog(window, cx);
                })),
            ZzClawMenuItem::action(t!("fileExplorer.cmDelete"))
                .icon("icons/delete.svg")
                .danger()
                .disabled(!can_delete)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_selected_transfer_delete_dialog(window, cx);
                })),
        ])
    }

    pub(in crate::features::pages::transfers) fn transfer_browser_context_menu_items(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Vec<ZzClawMenuItem> {
        match self.transfer.browser_view().context_target.clone() {
            TransferBrowserContextTarget::CurrentDirectory => {
                self.transfer_browser_current_context_menu_items(cx)
            }
            TransferBrowserContextTarget::ParentDirectory => {
                self.transfer_browser_parent_context_menu_items(cx)
            }
            TransferBrowserContextTarget::Entry(path) => {
                if self.transfer.rename_dialog_is_open() {
                    return Vec::new();
                }
                let Some(entry) = (if self.settings.summary().ui_file_explorer_view_mode
                    == zzclawterm_core::TransferBrowserViewMode::Tree
                {
                    self.selected_transfer_entry()
                } else {
                    self.transfer
                        .browser_view()
                        .entries
                        .iter()
                        .find(|entry| entry.matches_identity(&path))
                        .cloned()
                }) else {
                    return Vec::new();
                };
                self.transfer_browser_entry_context_menu_items(entry, cx)
            }
            TransferBrowserContextTarget::Suppressed => Vec::new(),
        }
    }

    pub(in crate::features::pages::transfers) fn transfer_browser_current_context_menu_items(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Vec<ZzClawMenuItem> {
        use super::context_menu_policy::{
            TransferContextMenuAction as Action, TransferContextMenuNode as Node,
            transfer_current_directory_context_menu_policy, transfer_visible_context_menu_nodes,
        };

        let policy = transfer_current_directory_context_menu_policy(
            self.transfer_context_terminal_available(),
        );
        let target_directory = self.transfer_browser_operation_target_directory();
        let local_backend = self.session.active_file_browser_backend()
            == Some(zzclawterm_files::file_browser::FileBrowserBackendKind::Local);
        let mut items = Vec::with_capacity(policy.len() + 2);
        if !local_backend {
            items.push(self.transfer_context_action_bar(false, cx));
            items.push(ZzClawMenuItem::separator());
        }
        let backend = if local_backend {
            zzclawterm_files::file_browser::FileBrowserBackendKind::Local
        } else {
            zzclawterm_files::file_browser::FileBrowserBackendKind::Remote
        };
        for node in transfer_visible_context_menu_nodes(policy, backend) {
            let item = match node {
                Node::Separator => ZzClawMenuItem::separator(),
                Node::Action(Action::Refresh) => {
                    ZzClawMenuItem::action(t!("fileExplorer.cmRefresh"))
                        .icon("icons/fe/refresh.svg")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.refresh_transfer_browser(window, cx);
                            this.defer_transfer_panel_snapshot_flush(cx);
                        }))
                }
                Node::Action(Action::Upload) => {
                    let upload_file_dir = target_directory.clone();
                    let upload_folder_dir = target_directory.clone();
                    let upload_contents_dir = target_directory.clone();
                    ZzClawMenuItem::submenu(
                        t!("fileExplorer.cmUpload"),
                        vec![
                            ZzClawMenuItem::action(t!("fileExplorer.upload"))
                                .icon("icons/fe/upload.svg")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.prompt_transfer_browser_upload_path_at(
                                        TransferPathPromptKind::UploadFile,
                                        upload_file_dir.clone(),
                                        cx,
                                    );
                                })),
                            ZzClawMenuItem::action(t!("fileExplorer.uploadFolder"))
                                .icon("icons/fe/upload-folder.svg")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.prompt_transfer_browser_upload_path_at(
                                        TransferPathPromptKind::UploadDirectory,
                                        upload_folder_dir.clone(),
                                        cx,
                                    );
                                })),
                            ZzClawMenuItem::action(t!("fileExplorer.uploadFolderContents"))
                                .icon("icons/fe/upload-folder.svg")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.prompt_transfer_browser_upload_path_at(
                                        TransferPathPromptKind::UploadDirectoryContents,
                                        upload_contents_dir.clone(),
                                        cx,
                                    );
                                })),
                        ],
                    )
                    .icon("icons/fe/upload.svg")
                }
                Node::Action(Action::NewFile) => ZzClawMenuItem::action(t!("fileExplorer.newFile"))
                    .icon("icons/fe/new-file.svg")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_transfer_new_file_dialog(window, cx);
                    })),
                Node::Action(Action::NewFolder) => {
                    ZzClawMenuItem::action(t!("fileExplorer.newFolder"))
                        .icon("icons/fe/new-folder.svg")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_transfer_new_folder_dialog(window, cx);
                        }))
                }
                Node::Action(Action::NewSymlink) => {
                    ZzClawMenuItem::action(t!("fileExplorer.newSymlink"))
                        .icon("icons/conn/symlink.svg")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_transfer_new_symlink_dialog(window, cx);
                        }))
                }
                Node::Action(Action::CopyDirectoryPath) => {
                    ZzClawMenuItem::action(t!("fileExplorer.cmCopyDirPath"))
                        .icon("icons/copy.svg")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.copy_current_transfer_browser_path(cx);
                        }))
                }
                Node::Action(Action::Terminal) => {
                    let enter_path = self.transfer_browser_operation_target_directory();
                    let new_terminal_path = enter_path.clone();
                    ZzClawMenuItem::submenu(
                        t!("fileExplorer.cmTerminal"),
                        vec![
                            ZzClawMenuItem::action(t!("fileExplorer.cmEnterDirectory")).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.enter_transfer_directory_in_terminal(&enter_path, cx);
                                }),
                            ),
                            ZzClawMenuItem::action(t!("fileExplorer.cmOpenDirectoryNewTerminal"))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_transfer_directory_in_new_terminal(
                                        &new_terminal_path,
                                        window,
                                        cx,
                                    );
                                })),
                            ZzClawMenuItem::separator(),
                            ZzClawMenuItem::action(t!("fileExplorer.cmTerminalDirPath"))
                                .icon("icons/fe/send-path.svg")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.send_current_transfer_browser_path_to_terminal(window, cx);
                                })),
                        ],
                    )
                    .icon("icons/fe/send-path.svg")
                }
                Node::Action(Action::Properties) => {
                    ZzClawMenuItem::action(t!("fileExplorer.cmProperties"))
                        .icon("icons/menu/info.svg")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_current_transfer_browser_properties(window, cx);
                        }))
                }
                // The current-directory policy only emits the nodes handled above;
                // anything else would be a policy/handler drift, so skip it.
                Node::Action(_) => continue,
            };
            items.push(item);
        }
        items
    }

    pub(in crate::features::pages::transfers) fn transfer_browser_parent_context_menu_items(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Vec<ZzClawMenuItem> {
        use super::context_menu_policy::{
            TransferContextMenuAction as Action, TransferContextMenuNode as Node,
            transfer_parent_directory_context_menu_policy,
        };

        let policy = transfer_parent_directory_context_menu_policy();
        let remote_backend = self.session.active_file_browser_backend()
            == Some(zzclawterm_files::file_browser::FileBrowserBackendKind::Remote);
        let mut items = Vec::with_capacity(policy.len() + 2);
        if remote_backend {
            items.push(self.transfer_context_action_bar(false, cx));
            items.push(ZzClawMenuItem::separator());
        }
        for node in policy {
            let item = match node {
                Node::Separator => ZzClawMenuItem::separator(),
                Node::Action(Action::GoUp) => ZzClawMenuItem::action(t!("fileExplorer.goUp"))
                    .icon("icons/fe/up.svg")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_transfer_parent_directory(window, cx);
                        this.defer_transfer_panel_snapshot_flush(cx);
                    })),
                Node::Action(Action::Refresh) => {
                    ZzClawMenuItem::action(t!("fileExplorer.cmRefresh"))
                        .icon("icons/fe/refresh.svg")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.refresh_transfer_browser(window, cx);
                            this.defer_transfer_panel_snapshot_flush(cx);
                        }))
                }
                Node::Action(_) => continue,
            };
            items.push(item);
        }
        items
    }

    pub(in crate::features::pages::transfers) fn transfer_browser_entry_context_menu_items(
        &mut self,
        entry: SftpFileEntry,
        cx: &mut Context<Self>,
    ) -> Vec<ZzClawMenuItem> {
        use super::context_menu_policy::{
            TransferContextMenuAction as Action, TransferContextMenuNode as Node,
            TransferEntryMenuCapabilities, transfer_entry_context_menu_policy,
            transfer_visible_context_menu_nodes,
        };

        let ai_actions = self.enabled_transfer_file_ai_actions_for_entry(&entry);
        let send_targets = self.transfer_send_to_targets();
        let is_tree_view = self.settings.summary().ui_file_explorer_view_mode
            == zzclawterm_core::TransferBrowserViewMode::Tree;
        let terminal_available = self.transfer_context_terminal_available();
        let original_session = self.session.active_id_owned();
        let policy = transfer_entry_context_menu_policy(TransferEntryMenuCapabilities {
            is_directory: entry.is_directory(),
            local_internal_editor: (self.session.active_file_browser_backend()
                != Some(zzclawterm_files::file_browser::FileBrowserBackendKind::Remote))
            .then(|| self.settings.summary().transfer_editor_type == "internal"),
            has_ai_actions: !ai_actions.is_empty(),
            has_send_targets: !send_targets.is_empty(),
            is_tree_view,
            terminal_available,
        });
        let local_backend = self.session.active_file_browser_backend()
            == Some(zzclawterm_files::file_browser::FileBrowserBackendKind::Local);
        let entry_backend = if local_backend {
            zzclawterm_files::file_browser::FileBrowserBackendKind::Local
        } else {
            zzclawterm_files::file_browser::FileBrowserBackendKind::Remote
        };
        let target_directory = if entry.is_directory() {
            entry.path.clone()
        } else {
            zzclawterm_files::file_browser::file_browser_parent(entry_backend, &entry.path)
        };
        let mut items = Vec::with_capacity(policy.len() + 2);
        if !local_backend {
            items.push(self.transfer_context_action_bar(true, cx));
            items.push(ZzClawMenuItem::separator());
        }

        let backend = if local_backend {
            zzclawterm_files::file_browser::FileBrowserBackendKind::Local
        } else {
            zzclawterm_files::file_browser::FileBrowserBackendKind::Remote
        };
        for node in transfer_visible_context_menu_nodes(policy, backend) {
            let item = match node {
                Node::Separator => ZzClawMenuItem::separator(),
                Node::Action(
                    action @ (Action::Open
                    | Action::Edit
                    | Action::Preview
                    | Action::OpenSystem
                    | Action::OpenInternal
                    | Action::OpenExternal),
                ) => {
                    use crate::features::transfers::file_open::FileOpenMode;
                    let (label, icon, mode) = match action {
                        Action::Open => (
                            t!("fileExplorer.cmOpen"),
                            "icons/session/folder-open.svg",
                            FileOpenMode::Default,
                        ),
                        Action::Edit => (
                            t!("fileManager.editFile"),
                            "icons/net/edit.svg",
                            FileOpenMode::Edit,
                        ),
                        Action::Preview => (
                            t!("fileExplorer.cmPreview"),
                            "icons/eye.svg",
                            FileOpenMode::Preview,
                        ),
                        Action::OpenSystem => (
                            t!("fileExplorer.cmOpenSystem"),
                            "icons/session/folder-open.svg",
                            FileOpenMode::System,
                        ),
                        Action::OpenInternal => (
                            t!("fileExplorer.cmOpenInternalEditor"),
                            "icons/net/edit.svg",
                            FileOpenMode::Edit,
                        ),
                        Action::OpenExternal => (
                            t!("fileExplorer.cmOpenExternalEditor"),
                            "icons/net/edit.svg",
                            FileOpenMode::Default,
                        ),
                        _ => unreachable!(),
                    };
                    let session = original_session.clone();
                    let file = entry.clone();
                    ZzClawMenuItem::action(label)
                        .icon(icon)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if this.session.active_id() != session.as_deref() {
                                return;
                            }
                            if action == Action::OpenExternal {
                                this.open_transfer_external_for_session(
                                    file.clone(),
                                    session.clone(),
                                    cx,
                                );
                            } else {
                                this.open_transfer_action(file.clone(), mode, window, cx);
                            }
                        }))
                }
                Node::Action(Action::Refresh) => {
                    ZzClawMenuItem::action(t!("fileExplorer.cmRefresh"))
                        .icon("icons/fe/refresh.svg")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.refresh_transfer_browser(window, cx);
                            this.defer_transfer_panel_snapshot_flush(cx);
                        }))
                }
                Node::Action(Action::Upload) => {
                    let upload_file_dir = target_directory.clone();
                    let upload_folder_dir = target_directory.clone();
                    let upload_contents_dir = target_directory.clone();
                    ZzClawMenuItem::submenu(
                        t!("fileExplorer.cmUpload"),
                        vec![
                            ZzClawMenuItem::action(t!("fileExplorer.upload"))
                                .icon("icons/fe/upload.svg")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.prompt_transfer_browser_upload_path_at(
                                        TransferPathPromptKind::UploadFile,
                                        upload_file_dir.clone(),
                                        cx,
                                    );
                                })),
                            ZzClawMenuItem::action(t!("fileExplorer.uploadFolder"))
                                .icon("icons/fe/upload-folder.svg")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.prompt_transfer_browser_upload_path_at(
                                        TransferPathPromptKind::UploadDirectory,
                                        upload_folder_dir.clone(),
                                        cx,
                                    );
                                })),
                            ZzClawMenuItem::action(t!("fileExplorer.uploadFolderContents"))
                                .icon("icons/fe/upload-folder.svg")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.prompt_transfer_browser_upload_path_at(
                                        TransferPathPromptKind::UploadDirectoryContents,
                                        upload_contents_dir.clone(),
                                        cx,
                                    );
                                })),
                        ],
                    )
                    .icon("icons/fe/upload.svg")
                }
                Node::Action(Action::Download) => {
                    ZzClawMenuItem::action(t!("fileExplorer.cmDownload"))
                        .icon("icons/fe/download.svg")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.start_selected_sftp_download_jobs(window, cx);
                            this.defer_transfer_panel_snapshot_flush(cx);
                        }))
                }
                Node::Action(Action::DownloadToDirectory) => {
                    ZzClawMenuItem::action(t!("fileExplorer.cmDownloadToDirectory"))
                        .icon("icons/fe/download.svg")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.start_selected_sftp_download_to_directory(window, cx);
                            this.defer_transfer_panel_snapshot_flush(cx);
                        }))
                }
                Node::Action(Action::Move) => ZzClawMenuItem::action(t!("fileExplorer.cmMove"))
                    .icon("icons/net/move.svg")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_transfer_move_dialog_for_selection(window, cx);
                    })),
                Node::Action(Action::SendTo) => {
                    let send_items = send_targets
                        .iter()
                        .map(|target| {
                            let target = target.clone();
                            ZzClawMenuItem::action(target.label.clone())
                                .shortcut(target.directory_hint())
                                .icon("icons/send.svg")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.start_send_selected_transfers_to_session(&target, cx);
                                    this.defer_transfer_panel_snapshot_flush(cx);
                                }))
                        })
                        .collect::<Vec<_>>();
                    ZzClawMenuItem::submenu(t!("fileExplorer.cmSendTo"), send_items)
                        .submenu_min_width(gpui::px(320.))
                        .icon("icons/send.svg")
                }
                Node::Action(Action::AddToFavorites) => {
                    let favorite_path = entry.path.clone();
                    ZzClawMenuItem::action(t!("fileExplorer.addToFavorites"))
                        .icon("icons/fe/star.svg")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.add_transfer_browser_favorite_path(favorite_path.clone(), cx);
                            this.defer_transfer_panel_snapshot_flush(cx);
                        }))
                }
                Node::Action(Action::CopyInfo) => ZzClawMenuItem::submenu(
                    t!("fileExplorer.cmCopyInfo"),
                    vec![
                        ZzClawMenuItem::action(t!("fileExplorer.cmCopyPath"))
                            .icon("icons/copy.svg")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.copy_selected_transfer_path(TransferPathPart::Full, cx);
                            })),
                        ZzClawMenuItem::action(t!("fileExplorer.cmCopyName"))
                            .icon("icons/copy.svg")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.copy_selected_transfer_path(TransferPathPart::Name, cx);
                            })),
                        ZzClawMenuItem::action(t!("fileExplorer.cmCopyDirPath"))
                            .icon("icons/copy.svg")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.copy_selected_transfer_path(TransferPathPart::Directory, cx);
                            })),
                    ],
                )
                .icon("icons/copy.svg"),
                Node::Action(Action::Terminal) => {
                    let mut terminal_items = Vec::new();
                    if super::context_menu_policy::transfer_directory_terminal_actions_visible(
                        entry.is_directory(),
                        entry.is_symlink(),
                    ) {
                        let enter_path = entry.path.clone();
                        let new_terminal_path = entry.path.clone();
                        terminal_items.extend([
                            ZzClawMenuItem::action(t!("fileExplorer.cmEnterDirectory")).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.enter_transfer_directory_in_terminal(&enter_path, cx);
                                }),
                            ),
                            ZzClawMenuItem::action(t!("fileExplorer.cmOpenDirectoryNewTerminal"))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_transfer_directory_in_new_terminal(
                                        &new_terminal_path,
                                        window,
                                        cx,
                                    );
                                })),
                            ZzClawMenuItem::separator(),
                        ]);
                    }
                    terminal_items.extend([
                        ZzClawMenuItem::action(t!("fileExplorer.cmTerminalPath"))
                            .icon("icons/fe/send-path.svg")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.send_selected_transfer_path_to_terminal(
                                    TransferPathPart::Full,
                                    window,
                                    cx,
                                );
                            })),
                        ZzClawMenuItem::action(t!("fileExplorer.cmTerminalName"))
                            .icon("icons/fe/send-path.svg")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.send_selected_transfer_path_to_terminal(
                                    TransferPathPart::Name,
                                    window,
                                    cx,
                                );
                            })),
                        ZzClawMenuItem::action(t!("fileExplorer.cmTerminalDirPath"))
                            .icon("icons/fe/send-path.svg")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.send_selected_transfer_path_to_terminal(
                                    TransferPathPart::Directory,
                                    window,
                                    cx,
                                );
                            })),
                    ]);
                    ZzClawMenuItem::submenu(t!("fileExplorer.cmTerminal"), terminal_items)
                        .icon("icons/fe/send-path.svg")
                }
                Node::Action(Action::Ai) => {
                    let ai_items = ai_actions
                        .iter()
                        .cloned()
                        .map(|action| {
                            let ai_entry = entry.clone();
                            ZzClawMenuItem::action(action.name.clone()).on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.start_transfer_file_ai_action(
                                        ai_entry.clone(),
                                        action.clone(),
                                        window,
                                        cx,
                                    );
                                },
                            ))
                        })
                        .collect();
                    ZzClawMenuItem::submenu("AI", ai_items).icon("icons/ai.svg")
                }
                Node::Action(Action::Properties) => {
                    ZzClawMenuItem::action(t!("fileExplorer.cmProperties"))
                        .icon("icons/menu/info.svg")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_selected_transfer_properties(window, cx);
                        }))
                }
                Node::Action(Action::NewFile) => {
                    let target_directory = target_directory.clone();
                    ZzClawMenuItem::action(t!("fileExplorer.newFile"))
                        .icon("icons/fe/new-file.svg")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_transfer_new_file_dialog_at(
                                target_directory.clone(),
                                window,
                                cx,
                            );
                        }))
                }
                Node::Action(Action::NewFolder) => {
                    let target_directory = target_directory.clone();
                    ZzClawMenuItem::action(t!("fileExplorer.newFolder"))
                        .icon("icons/fe/new-folder.svg")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_transfer_new_folder_dialog_at(
                                target_directory.clone(),
                                window,
                                cx,
                            );
                        }))
                }
                Node::Action(Action::NewSymlink) => {
                    let target_directory = target_directory.clone();
                    ZzClawMenuItem::action(t!("fileExplorer.newSymlink"))
                        .icon("icons/conn/symlink.svg")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_transfer_new_symlink_dialog_at(
                                target_directory.clone(),
                                window,
                                cx,
                            );
                        }))
                }
                Node::Action(Action::GoUp | Action::CopyDirectoryPath) => continue,
            };
            items.push(item);
        }
        items
    }
}
