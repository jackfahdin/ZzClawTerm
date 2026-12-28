use crate::features::shell::status::shell_status;
use rust_i18n::t;

use std::time::Duration;

use gpui::{Context, Window};

use crate::features::formatting::{normalize_startup_command, short_id};
use crate::features::shell::ReferencedTabHide;
use crate::features::shell::session_tabs::SessionStripTabId;
use crate::features::{AppLifecycleEvent, ZzClawTermApp};
use crate::models::StartupCommandRequest;
use crate::models::session::StartupCommandOrigin;
use crate::terminal::INITIAL_TERMINAL_BANNER;
use crate::terminal::initial_terminal_screen;

/// 单个会话或面板关闭操作的实际结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::features) enum PaneCloseOutcome {
    Closed,
    Submitted,
    Blocked,
    Failed,
    Hidden,
}

#[derive(Default)]
pub(in crate::features) struct InterruptedCloseReport {
    closed: usize,
    submitted: usize,
    failed: usize,
    locked_tab_roots: Vec<String>,
    reported_error: bool,
}

impl InterruptedCloseReport {
    fn outstanding(&self) -> usize {
        self.submitted + self.failed + self.locked_tab_roots.len()
    }

    fn status_text(&self) -> Option<String> {
        if self.closed == 0
            && self.submitted == 0
            && self.failed > 0
            && self.locked_tab_roots.is_empty()
        {
            return None;
        }
        if self.reported_error && self.outstanding() == 0 {
            return None;
        }
        if self.outstanding() == 0 {
            return Some("closed all interrupted sessions".to_string());
        }
        let mut parts = Vec::new();
        if self.closed > 0 {
            parts.push(format!("closed {} interrupted session(s)", self.closed));
        }
        if self.submitted > 0 {
            parts.push(format!("{} close(s) pending", self.submitted));
        }
        if self.failed > 0 {
            parts.push(format!("{} failed to close", self.failed));
        }
        if !self.locked_tab_roots.is_empty() {
            parts.push(format!(
                "{} locked tab(s) left open",
                self.locked_tab_roots.len()
            ));
        }
        Some(parts.join("; "))
    }
}

impl ZzClawTermApp {
    pub(in crate::features) fn schedule_startup_command(
        &mut self,
        session_id: String,
        mut startup_command: StartupCommandRequest,
        cx: &mut Context<Self>,
    ) {
        if let StartupCommandOrigin::InheritedDirectory { input_token } =
            &mut startup_command.origin
        {
            if !self.settings.summary().terminal_duplicate_inherit_cwd {
                self.terminal.cancel_pending_automatic_input(&session_id);
                return;
            }
            if input_token.is_none() {
                *input_token = Some(
                    self.terminal
                        .begin_directory_inheritance(session_id.clone()),
                );
            }
        }
        let waiting_for_shell_context = startup_command.is_directory_inheritance()
            && self.commands.command_context(&session_id).is_none();
        if let Some(metadata) = self.session.metadata_mut(&session_id) {
            if metadata.disconnected
                || metadata.ssh_runtime_mode()
                    == Some(zzclawterm_core::models::ssh_runtime::SshRuntimeMode::Sftp)
            {
                if startup_command.is_directory_inheritance() {
                    self.terminal.cancel_pending_automatic_input(&session_id);
                }
                return;
            }
            if metadata.ssh_config.is_some()
                && (metadata.confirmed_ssh_runtime_mode.is_none() || waiting_for_shell_context)
            {
                metadata.pending_ssh_startup_command = Some(startup_command);
                return;
            }
        } else {
            if startup_command.is_directory_inheritance() {
                self.terminal.cancel_pending_automatic_input(&session_id);
            }
            return;
        }
        let command = normalize_startup_command(&startup_command.command);
        if command.trim().is_empty() {
            return;
        }
        let delay_ms = startup_command.delay_ms.min(60_000);
        self.shell.set_operation(shell_status!(
            "terminalStatus.scheduledStartupCommandFor",
            Ready,
            value = short_id(&session_id)
        ));
        cx.spawn(async move |this, cx| {
            if delay_ms > 0 {
                cx.background_executor()
                    .timer(Duration::from_millis(delay_ms))
                    .await;
            }
            let _ = this.update(cx, |this, cx| {
                if let StartupCommandOrigin::InheritedDirectory { input_token } =
                    startup_command.origin
                {
                    // Consume ownership even if the new connection ended up in
                    // a different runtime mode or the setting was disabled.
                    if !input_token.is_some_and(|token| {
                        this.terminal.take_directory_inheritance(&session_id, token)
                    }) || !this.settings.summary().terminal_duplicate_inherit_cwd
                        || !this.session_supports_directory_inheritance(&session_id)
                    {
                        return;
                    }
                }
                if this
                    .session
                    .metadata(&session_id)
                    .is_none_or(|metadata| metadata.disconnected)
                    || this.session_is_sftp_only(&session_id)
                {
                    return;
                }
                if this.send_terminal_input_to_session(session_id, command.into_bytes(), cx) {
                    this.shell
                        .set_operation(shell_status!("terminalStatus.startupCommandSent", Ready));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Opt-in wake for an idle reconnected console. Competing input invalidates
    /// the token so this Enter cannot submit a command the user has begun typing.
    pub(in crate::features) fn schedule_serial_reconnect_enter(
        &mut self,
        session_id: String,
        cx: &mut Context<Self>,
    ) {
        if !self.settings.summary().terminal_serial_reconnect_send_enter
            || self.session.metadata(&session_id).is_none_or(|metadata| {
                metadata.disconnected
                    || !matches!(
                        metadata.launch_config,
                        crate::models::SessionLaunchConfig::Serial(_)
                    )
            })
        {
            return;
        }
        let token = self
            .terminal
            .begin_serial_reconnect_enter(session_id.clone());
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            let _ = this.update(cx, |this, cx| {
                if !this
                    .terminal
                    .take_serial_reconnect_enter(&session_id, token)
                    || !this.settings.summary().terminal_serial_reconnect_send_enter
                    || this.session.metadata(&session_id).is_none_or(|metadata| {
                        metadata.disconnected
                            || !matches!(
                                metadata.launch_config,
                                crate::models::SessionLaunchConfig::Serial(_)
                            )
                    })
                {
                    return;
                }
                // Keep this wake out of command history and synchronized input.
                if this
                    .write_session_raw_input_recorded(&session_id, b"\r")
                    .is_ok()
                {
                    this.terminal.view.frame_pipeline.arm_output_event_wake();
                    this.arm_terminal_input_wake(cx);
                    this.shell
                        .set_operation(shell_status!("terminalStatus.serialEnter", Ready));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(in crate::features) fn close_active_session(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(key) = self.active_workspace_tab() {
            match crate::models::WorkspaceTabId::from_layout_key(&key) {
                crate::models::WorkspaceTabId::Settings => {
                    self.request_settings_tab_close(window, cx);
                    return;
                }
                id if !id.is_session() => {
                    self.request_workspace_tabs_close(vec![key], None, cx);
                    return;
                }
                _ => {}
            }
        }
        let Some(session_id) = self.session.active_id_owned() else {
            self.shell
                .set_operation(shell_status!("terminalStatus.noActiveSession", Ready));
            cx.notify();
            return;
        };
        self.close_session(self.tab_root_for_session(&session_id), cx);
    }

    pub(in crate::features) fn close_session(
        &mut self,
        session_id: String,
        cx: &mut Context<Self>,
    ) -> PaneCloseOutcome {
        self.terminal.cancel_pending_automatic_input(&session_id);
        match self.hide_referenced_session_tab(&session_id, cx) {
            ReferencedTabHide::NotReferenced => {}
            ReferencedTabHide::Hidden => return PaneCloseOutcome::Hidden,
            ReferencedTabHide::Locked => return PaneCloseOutcome::Blocked,
        }
        if self.tab_tree_is_locked(&session_id) {
            self.notify_locked_tab_close_blocked(cx);
            return PaneCloseOutcome::Blocked;
        }
        self.extension_session_event(&session_id, false, cx);
        let preferred_next = self.shell.terminal_window_tree().and_then(|mut root| {
            let group = root.leaf_for_tab(&session_id).map(str::to_string)?;
            let groups = root.leaf_ids();
            let index = groups.iter().position(|id| id == &group).unwrap_or(0);
            let next = root.remove_tab(&session_id)?;
            let surviving = next.leaf_ids();
            let group = if next.leaf_tabs(&group).is_some() {
                group
            } else {
                surviving
                    .get(index.min(surviving.len().saturating_sub(1)))?
                    .clone()
            };
            next.leaf_tabs(&group)?.1.map(str::to_string)
        });
        // Tauri: closing a strip tab closes the whole tab tree; closing a secondary leaf
        // only removes that pane. Strip close uses the tab-root id.
        let mut close_ids = if !self.is_secondary_pane_session(&session_id) {
            if let Some(root) = self.shell.workspace_pane_root(&session_id) {
                root.session_ids()
            } else {
                vec![session_id.clone()]
            }
        } else {
            vec![session_id.clone()]
        };
        // A tmux tab projects pane leaves, but the host SSH worker still owns
        // the control client. Closing the tab releases that host as well.
        if self.tmux.has_host(&session_id) && !close_ids.contains(&session_id) {
            close_ids.insert(0, session_id.clone());
        }
        let was_active = self
            .session
            .active_id()
            .is_some_and(|active_id| close_ids.iter().any(|id| id == active_id));
        // A pane that fails to close must not abandon the rest of the tab tree half
        // torn down: the remaining panes still close and the layout is still pruned.
        let mut close_error = None;
        let mut closed_any = false;
        let mut closed_failed_remote = false;
        for close_id in &close_ids {
            // A Failed/Disconnected remote-desktop tab is display-only: its
            // backend ownership was already released when the session entered
            // that state (see `drain_remote_desktop_queues`). A manager close
            // error here can only mean a reaper hiccup or a leaked helper
            // process; stranding the tab's UI state on that error leaves a
            // blank orphan pane instead of the workspace, so close anyway.
            let failed_remote = matches!(
                self.remote_desktop.session_view_state(close_id),
                Some(
                    zzclawterm_remote_desktop::RemoteDesktopViewState::Failed
                        | zzclawterm_remote_desktop::RemoteDesktopViewState::Disconnected
                )
            );
            let disconnected = self.session.is_disconnected(close_id) || failed_remote;
            if failed_remote {
                closed_failed_remote = true;
            }
            let close_result = if matches!(
                self.android.kind(close_id),
                Some(
                    zzclawterm_core::models::android::AndroidViewKind::Files
                        | zzclawterm_core::models::android::AndroidViewKind::Screen
                )
            ) {
                Ok(())
            } else if self.remote_desktop.is_session(close_id) {
                self.close_remote_desktop_runtime(close_id, cx)
            } else if crate::models::is_playback_session_id(close_id)
                || self
                    .session
                    .session_info(close_id)
                    .is_some_and(|info| info.kind == zzclawterm_transport::SessionKind::Ftp)
            {
                // FTP views and local replays own no SessionManager channel.
                Ok(())
            } else {
                self.session
                    .manager()
                    .close_detached(close_id)
                    .map_err(anyhow::Error::from)
            };
            match close_result {
                Ok(()) => {}
                Err(_) if disconnected => {}
                Err(error) if !disconnected && !self.session.has_session(close_id) => {
                    close_error.get_or_insert(error);
                    continue;
                }
                Err(error) => {
                    close_error.get_or_insert(error);
                    continue;
                }
            }
            self.cleanup_recording_for_session(close_id);
            self.remove_session_state(close_id, cx);
            closed_any = true;
        }
        if !closed_any && let Some(error) = close_error.take() {
            self.shell.set_operation(shell_status!(
                "terminalStatus.closeFailed",
                Attention,
                error = error
            ));
            cx.notify();
            return PaneCloseOutcome::Failed;
        }
        self.prune_workspace_split();
        if was_active {
            self.ai.reset_agent_runtime();
            self.sync_session_event_bridge_policy();
            if let Some(next_tab) = preferred_next
                .filter(|id| self.workspace_tab_ids().contains(id))
                .or_else(|| {
                    self.session
                        .next_session_after(&session_id)
                        .filter(|id| !self.shell.session_tab_is_hidden(id))
                })
                .or_else(|| self.workspace_tab_ids().first().cloned())
            {
                self.activate_workspace_tab(&next_tab, cx);
                self.shell
                    .set_operation(shell_status!("terminalStatus.sessionClosed", Ready));
            } else {
                self.session.clear_active_session();
                self.sync_ai_active_scope(cx);
                self.terminal.view.output = String::from(INITIAL_TERMINAL_BANNER);
                self.terminal.view.output_decoder.reset_decoder();
                self.terminal.view.screen = initial_terminal_screen();
                if let Err(error) = self
                    .terminal
                    .view
                    .screen
                    .set_encoding(&self.settings.summary().interaction_default_encoding)
                {
                    self.shell
                        .set_error(crate::features::terminal::encoding_error_text(error));
                }
                self.shell
                    .set_operation(shell_status!("terminalStatus.sessionClosed", Ready));
            }
        } else {
            self.shell.set_operation(shell_status!(
                "terminalStatus.closed",
                Ready,
                value = short_id(&session_id)
            ));
        }
        // Failed start requests own their retry tabs independently of established
        // remote-desktop sessions. Only dismiss a residual summary when no failed
        // request remains; closing this session must never discard another request.
        if closed_failed_remote && !self.session.start_has_failed() {
            self.shell.clear_last_connect_failure();
        }
        // Closing the last tab can leave `active_id` pointing at a session that
        // no longer exists (a stale legacy split wins the next-tab selection
        // during pruning). An active dead session renders an empty terminal
        // canvas, so clear it and let the workspace show its empty state.
        let dead_active = self.session.active_id_owned().filter(|id| {
            crate::models::WorkspaceTabId::from_layout_key(id).is_terminal_session()
                && !self.session.has_session(id)
                && !self.remote_desktop.is_session(id)
                && !self.session.start_reconnect_is_pending(id)
        });
        if dead_active.is_some() {
            self.session.clear_active_session();
            self.sync_ai_active_scope(cx);
        }
        let had_close_error = close_error.is_some();
        if let Some(error) = close_error {
            self.shell.set_operation(shell_status!(
                "terminalStatus.closeFailed",
                Attention,
                error = error
            ));
        }
        cx.notify();
        if had_close_error {
            PaneCloseOutcome::Failed
        } else {
            PaneCloseOutcome::Closed
        }
    }

    pub(in crate::features) fn close_tab_active_pane(
        &mut self,
        tab_root_id: &str,
        cx: &mut Context<Self>,
    ) -> PaneCloseOutcome {
        let pane_id = self.active_pane_for_tab_root(tab_root_id);
        self.close_tab_pane(tab_root_id, &pane_id, cx)
    }

    /// 关闭标签树中的指定面板，保留同一标签中的其他面板。
    pub(in crate::features) fn close_tab_pane(
        &mut self,
        tab_root_id: &str,
        pane_id: &str,
        cx: &mut Context<Self>,
    ) -> PaneCloseOutcome {
        if self.tab_tree_is_locked(tab_root_id) {
            self.notify_locked_tab_close_blocked(cx);
            return PaneCloseOutcome::Blocked;
        }
        let pane_id = pane_id.to_string();
        if self.tmux.pane_for_session(&pane_id).is_some() {
            // tmux 面板的远端关闭需要等待布局事件确认，本地不能提前销毁。
            if let Err(error) = self.session.manager().tmux_close_pane(&pane_id) {
                self.shell.set_operation(shell_status!(
                    "terminalStatus.closeFailed",
                    Attention,
                    error = error
                ));
                cx.notify();
                return PaneCloseOutcome::Failed;
            }
            cx.notify();
            return PaneCloseOutcome::Submitted;
        }
        if self.tab_tree_session_ids(tab_root_id).len() <= 1 {
            return self.close_session(tab_root_id.to_string(), cx);
        }

        if pane_id == tab_root_id
            && let Some(survivor_id) = self
                .tab_tree_session_ids(tab_root_id)
                .into_iter()
                .find(|id| id != &pane_id)
        {
            self.session
                .migrate_tab_root_presentation(tab_root_id, &survivor_id);
            self.shell
                .rekey_workspace_pane_root(tab_root_id, survivor_id);
        }

        if self.workspace_references_session(&pane_id, cx) {
            let next = self
                .tab_tree_session_ids(&pane_id)
                .into_iter()
                .find(|id| id != &pane_id)
                .or_else(|| {
                    self.tab_tree_session_ids(tab_root_id)
                        .into_iter()
                        .find(|id| id != &pane_id)
                });
            self.shell.hide_workspace_session(&pane_id);
            self.prune_workspace_split();
            self.reconcile_terminal_windows();
            if let Some(next) = next {
                self.activate_session_id(&next, cx);
            }
            self.persist_open_tabs();
            cx.notify();
            return PaneCloseOutcome::Hidden;
        }
        let was_active = self.session.active_id() == Some(pane_id.as_str());
        let disconnected = self.session.is_disconnected(&pane_id)
            || matches!(
                self.remote_desktop.session_view_state(&pane_id),
                Some(
                    zzclawterm_remote_desktop::RemoteDesktopViewState::Failed
                        | zzclawterm_remote_desktop::RemoteDesktopViewState::Disconnected
                )
            );
        let close_result = if self.remote_desktop.is_session(&pane_id) {
            self.close_remote_desktop_runtime(&pane_id, cx)
        } else {
            self.session
                .manager()
                .close(&pane_id)
                .map_err(anyhow::Error::from)
        };
        match close_result {
            Ok(()) => {}
            Err(_) if disconnected => {}
            Err(error) if !disconnected && !self.session.has_session(&pane_id) => {
                self.shell.set_operation(shell_status!(
                    "terminalStatus.closeFailed",
                    Attention,
                    error = error
                ));
                cx.notify();
                return PaneCloseOutcome::Failed;
            }
            Err(_) => {}
        }
        self.cleanup_recording_for_session(&pane_id);
        self.remove_session_state(&pane_id, cx);
        self.prune_workspace_split();
        if was_active {
            self.ai.reset_agent_runtime();
            self.sync_session_event_bridge_policy();
            let next = self
                .tab_tree_session_ids(tab_root_id)
                .into_iter()
                .find(|id| self.session.has_session(id))
                .or_else(|| self.session.next_session_after(&pane_id));
            if let Some(next_session_id) = next {
                self.activate_session_id(&next_session_id, cx);
            } else {
                self.session.clear_active_session();
                self.sync_ai_active_scope(cx);
            }
        }
        self.shell.set_operation(shell_status!(
            "terminalStatus.closed",
            Ready,
            value = short_id(&pane_id)
        ));
        cx.notify();
        PaneCloseOutcome::Closed
    }

    pub(in crate::features) fn handle_window_minimize(
        &mut self,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        window.minimize_window();
    }

    pub(crate) fn handle_window_close_request(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.handle_window_close_request_with_count(
            self.session.ordered_sessions().len(),
            window,
            cx,
        );
    }

    pub(crate) fn handle_window_close_request_with_count(
        &mut self,
        open_sessions: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.update.read(cx).system_install_busy() {
            self.notify_operation(
                "update-in-progress",
                zzclawterm_ui::notification::ZzClawNotificationKind::Warning,
                rust_i18n::t!("updater.waitForInstall").to_string(),
                cx,
            );
            return;
        }
        #[cfg(target_os = "linux")]
        self.cancel_update_password(cx);
        if self.settings.theme_designer().submitting {
            cx.emit(AppLifecycleEvent::ShutdownCancelled);
            return;
        }
        if self.settings.theme_designer().dirty() {
            self.begin_settings_draft(cx);
            self.open_settings_workspace_tab(cx);
            self.theme_designer_action(
                crate::features::settings::theme_designer::ThemeIntent::Quit(open_sessions),
                cx,
            );
            return;
        }
        if self.request_settings_quit_confirmation(open_sessions, window, cx) {
            return;
        }
        if self.settings.summary().confirm_on_close && open_sessions > 0 {
            // Reuse the close-all confirmation as the quit-with-sessions gate.
            // A title-bar close control can also produce the native window-close
            // callback, so retain the existing modal rather than stacking a
            // second confirmation for the same close request.
            if self.session.dialog_should_quit_after_close_all() {
                return;
            }
            self.session.dialog_request_quit_after_close_all();
            self.open_close_all_sessions_confirm(window, cx);
            self.shell.set_operation(shell_status!(
                "terminalStatus.confirmCloseSessionSStillOpen",
                Ready,
                open_sessions = open_sessions
            ));
            cx.notify();
            return;
        }
        if self.has_unconfirmed_editor_changes(cx) {
            let targets = self
                .transfer
                .editor_documents()
                .iter()
                .map(|doc| crate::models::WorkspaceTabId::Editor(doc.id.clone()).layout_key())
                .chain(self.notes.all_editor_keys())
                .collect();
            self.request_workspace_tabs_close(targets, Some(open_sessions), cx);
            return;
        }
        // Persist workspace before exit when startup restore is enabled.
        if self.settings.summary().startup_mode.restores_last_session() {
            self.flush_open_tabs_now(cx);
        }
        if self.prepare_native_update_exit(cx) {
            cx.emit(AppLifecycleEvent::ShutdownRequested);
        }
    }

    pub(in crate::features) fn open_close_all_sessions_confirm(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.session.ordered_sessions().is_empty() {
            self.shell
                .set_operation(shell_status!("terminalStatus.noSessionsToClose", Ready));
            cx.notify();
            return;
        }
        self.session.dialog_open_close_all_sessions_confirm();
        self.shell.set_operation(shell_status!(
            "terminalStatus.closeAllSessionsConfirmationOpened",
            Ready
        ));
        let title_key = if self.session.dialog_should_quit_after_close_all() {
            "dialog.confirmClose"
        } else {
            "tabCtx.closeAll"
        };
        let description_key = if self.session.dialog_should_quit_after_close_all() {
            "dialog.confirmCloseDesc"
        } else {
            "tabCtx.closeAllConfirm"
        };
        let action_key = if self.session.dialog_should_quit_after_close_all() {
            "dialog.confirmCloseAction"
        } else {
            "tabCtx.closeAll"
        };
        self.open_confirm_dialog_with_cancel(
            (
                t!(title_key).to_string(),
                t!(description_key).to_string(),
                t!(action_key).to_string(),
                true,
                |app, window, cx| app.confirm_close_all_sessions(window, cx),
                |app, cx| app.cancel_close_all_sessions_confirm(cx),
            ),
            window,
            cx,
        );
        cx.notify();
    }

    pub(in crate::features) fn cancel_close_all_sessions_confirm(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if self.session.dialog_should_quit_after_close_all() {
            self.cancel_editor_exit_approval(cx);
            cx.emit(AppLifecycleEvent::ShutdownCancelled);
        }
        self.update
            .update(cx, |update, _| update.install_requested = false);
        self.session.dialog_cancel_close_all_sessions_confirm();
        self.shell.set_operation(shell_status!(
            "terminalStatus.closeAllSessionsCancelled",
            Ready
        ));
        cx.notify();
    }

    pub(in crate::features) fn confirm_close_all_sessions(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let quit_after = self.session.dialog_take_close_all_sessions_confirm();
        if quit_after {
            self.handle_window_close_request_with_count(0, window, cx);
            return true;
        }
        self.close_all_sessions(cx);
        cx.notify();
        true
    }

    fn session_start_close_targets(
        &self,
        group: &Option<String>,
        after_anchor: Option<&str>,
    ) -> Vec<(String, bool)> {
        let strip = self.session_strip_tabs(group);
        let start_index = match after_anchor {
            None => 0,
            Some(anchor) => match strip.iter().position(|tab| {
                matches!(&tab.id, SessionStripTabId::Workspace(id) if id.layout_key() == anchor)
            }) {
                Some(index) => index + 1,
                None => return Vec::new(),
            },
        };
        strip[start_index..]
            .iter()
            .filter_map(|tab| {
                tab.id
                    .is_start()
                    .then(|| tab.request_id.clone())
                    .flatten()
                    .map(|request_id| (request_id, tab.error.is_some()))
            })
            .collect()
    }

    fn close_session_start_targets(
        &mut self,
        targets: Vec<(String, bool)>,
        cx: &mut Context<Self>,
    ) {
        for (request_id, failed) in targets {
            if failed {
                self.close_failed_session_start(request_id, cx);
            } else {
                self.close_pending_session_start(request_id, cx);
            }
        }
    }

    /// 当前是否存在仍显示在标签栏中的中断会话。
    pub(in crate::features) fn has_interrupted_sessions(&self) -> bool {
        self.session_start_close_targets(&None, None)
            .iter()
            .any(|(_, failed)| *failed)
            || self
                .session
                .ordered_sessions()
                .iter()
                .any(|session| self.interrupted_target_visible(&session.id))
            || self
                .remote_desktop
                .interrupted_session_ids()
                .iter()
                .any(|id| self.interrupted_target_visible(id))
    }

    fn interrupted_target_visible(&self, session_id: &str) -> bool {
        let reconnect_pending = self.session.start_reconnect_is_pending(session_id)
            || self.remote_desktop.start_is_pending(session_id);
        (self.session.metadata(session_id).is_some() || self.remote_desktop.is_session(session_id))
            && !self.shell.session_tab_is_hidden(session_id)
            && !reconnect_pending
            && (self.session.is_disconnected(session_id)
                || self.remote_desktop.is_interrupted_view(session_id))
    }

    fn interrupted_close_target_gone(&self, session_id: &str) -> bool {
        !self.session.has_session(session_id) && !self.remote_desktop.is_session(session_id)
    }

    fn close_interrupted_panes(
        &mut self,
        pane_ids: Vec<String>,
        cx: &mut Context<Self>,
    ) -> InterruptedCloseReport {
        let mut report = InterruptedCloseReport::default();
        for pane_id in pane_ids {
            if !self.interrupted_target_visible(&pane_id) {
                continue;
            }
            let tab_root = self.tab_root_for_session(&pane_id);
            if self.tab_tree_is_locked(&tab_root) {
                if !report.locked_tab_roots.contains(&tab_root) {
                    report.locked_tab_roots.push(tab_root);
                }
                continue;
            }
            let outcome = if self.tmux.pane_for_session(&pane_id).is_some() {
                self.close_tab_pane(&tab_root, &pane_id, cx)
            } else if self.tab_tree_session_ids(&tab_root).len() <= 1 {
                self.close_session(pane_id.clone(), cx)
            } else {
                self.close_tab_pane(&tab_root, &pane_id, cx)
            };
            let gone = self.interrupted_close_target_gone(&pane_id);
            match outcome {
                PaneCloseOutcome::Blocked => {
                    if !report.locked_tab_roots.contains(&tab_root) {
                        report.locked_tab_roots.push(tab_root);
                    }
                }
                PaneCloseOutcome::Submitted if !gone => report.submitted += 1,
                PaneCloseOutcome::Submitted => report.closed += 1,
                PaneCloseOutcome::Failed if gone => {
                    report.closed += 1;
                    report.reported_error = true;
                }
                PaneCloseOutcome::Failed => report.failed += 1,
                PaneCloseOutcome::Hidden => report.closed += 1,
                PaneCloseOutcome::Closed if gone => report.closed += 1,
                PaneCloseOutcome::Closed => report.failed += 1,
            }
        }
        self.reconcile_terminal_windows();
        self.persist_open_tabs();
        cx.notify();
        report
    }

    pub(in crate::features) fn close_all_interrupted_sessions(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let starts: Vec<(String, bool)> = self
            .session_start_close_targets(&None, None)
            .into_iter()
            .filter(|(_, failed)| *failed)
            .collect();
        let mut disconnected: Vec<String> = self
            .session
            .ordered_sessions()
            .iter()
            .filter(|session| self.interrupted_target_visible(&session.id))
            .map(|session| session.id.clone())
            .collect();
        for id in self.remote_desktop.interrupted_session_ids() {
            if !disconnected.contains(&id) && self.interrupted_target_visible(&id) {
                disconnected.push(id);
            }
        }
        if starts.is_empty() && disconnected.is_empty() {
            self.shell
                .set_status("no interrupted sessions to close".to_string());
            cx.notify();
            return;
        }
        self.close_session_start_targets(starts, cx);
        if disconnected.is_empty() {
            self.shell
                .set_status("closed all interrupted connections".to_string());
            cx.notify();
            return;
        }
        let sessions = disconnected.clone();
        self.open_confirm_dialog_with_cancel(
            (
                t!("tabCtx.closeAllInterrupted").to_string(),
                t!(
                    "dialog.confirmCloseInterrupted",
                    sessions = disconnected.len()
                )
                .to_string(),
                t!("tabCtx.closeAllInterrupted").to_string(),
                true,
                move |app, _window, cx| {
                    let still: Vec<String> = sessions
                        .iter()
                        .filter(|id| app.interrupted_target_visible(id))
                        .cloned()
                        .collect();
                    if still.is_empty() {
                        app.shell
                            .set_status("no interrupted sessions to close".to_string());
                        cx.notify();
                        return true;
                    }
                    let report = app.close_interrupted_panes(still, cx);
                    if let Some(status) = report.status_text() {
                        app.shell.set_status(status);
                    }
                    cx.notify();
                    true
                },
                |app, cx| {
                    app.shell
                        .set_status("close interrupted sessions cancelled".to_string());
                    cx.notify();
                },
            ),
            window,
            cx,
        );
        cx.notify();
    }

    pub(in crate::features) fn close_all_sessions(&mut self, cx: &mut Context<Self>) {
        let starts = self.session_start_close_targets(&None, None);
        self.close_session_start_targets(starts, cx);
        self.request_workspace_tabs_close(self.workspace_tab_ids(), None, cx);
    }

    pub(in crate::features) fn close_inactive_sessions(
        &mut self,
        keep_session_id: String,
        cx: &mut Context<Self>,
    ) {
        let group = self.shell.terminal_group_for_tab(&keep_session_id);
        let tabs = group
            .as_deref()
            .and_then(|group| self.shell.terminal_group_tabs(group))
            .map(|(tabs, _)| tabs)
            .unwrap_or_else(|| self.workspace_tab_ids());
        let starts = self.session_start_close_targets(&group, None);
        self.close_session_start_targets(starts, cx);
        let targets = tabs
            .into_iter()
            .filter(|key| key != &keep_session_id)
            .collect();
        self.activate_workspace_tab(&keep_session_id, cx);
        self.request_workspace_tabs_close(targets, None, cx);
    }

    pub(in crate::features) fn close_sessions_to_right(
        &mut self,
        anchor_session_id: String,
        cx: &mut Context<Self>,
    ) {
        let group = self.shell.terminal_group_for_tab(&anchor_session_id);
        let tabs = group
            .as_deref()
            .and_then(|group| self.shell.terminal_group_tabs(group))
            .map(|(tabs, _)| tabs)
            .unwrap_or_else(|| self.workspace_tab_ids());
        let Some(index) = tabs.iter().position(|key| key == &anchor_session_id) else {
            return;
        };
        let starts = self.session_start_close_targets(&group, Some(&anchor_session_id));
        self.close_session_start_targets(starts, cx);
        self.request_workspace_tabs_close(tabs.into_iter().skip(index + 1).collect(), None, cx);
    }

    pub(in crate::features) fn navigate_terminal_command(
        &mut self,
        action: zzclawterm_terminal::command_navigation::CommandNavigationAction,
        cx: &mut Context<Self>,
    ) {
        if let Some(session_id) = self.session.active_id_owned() {
            self.terminal.view.frame_pipeline.navigate_command(
                session_id.clone(),
                action,
                self.terminal_display_offset_for_session(Some(&session_id)),
                self.terminal
                    .view
                    .views
                    .get(&session_id)
                    .map_or_else(Default::default, |view| view.history_state()),
            );
            self.terminal.view.frame_pipeline.arm_event_wakes();
        }
        cx.notify();
    }

    pub(in crate::features) fn clear_terminal(&mut self, cx: &mut Context<Self>) {
        self.clear_terminal_selection(cx);
        self.terminal.menus.actions_open = false;
        if let Some(session_id) = self.session.active_id() {
            self.terminal
                .view
                .frame_pipeline
                .clear_session_except_input(session_id.to_string());
            self.terminal.view.frame_pipeline.arm_event_wakes();
            self.shell.set_operation(shell_status!(
                "terminalStatus.terminalClearRequested",
                Ready
            ));
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::InterruptedCloseReport;
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{AppContext as _, EmptyView, TestAppContext, WindowOptions};
    use zzclawterm_core::test_support::TestTempDir;

    use crate::features::AppLifecycleEvent;
    use crate::features::test_support::app_with_visible_local_session;

    #[derive(Clone, Copy)]
    enum CloseRequest {
        Window,
        ExplicitQuit,
    }

    fn close_request_outcome(
        workspace_count: usize,
        confirm_on_close: bool,
        minimizable: bool,
        request: CloseRequest,
    ) -> (usize, bool) {
        let root = TestTempDir::new("zzclawterm-window-close");
        let controller_root = TestTempDir::new("zzclawterm-close-workspaces");
        let mut cx = TestAppContext::single();
        let _test_app_cleanup = crate::test_support::TestAppCleanup::new(&cx);
        let app = app_with_visible_local_session(&mut cx, root.path(), "session");
        app.update(&mut cx, |app, cx| {
            let mut summary = app.settings.summary().clone();
            summary.confirm_on_close = confirm_on_close;
            summary.startup_mode = zzclawterm_core::models::startup::StartupMode::None;
            app.settings.replace_summary(summary);
            app.sync_component_theme(cx);
        });

        let runtime = zzclawterm_core::AppRuntime::from_parts_for_test(
            zzclawterm_core::RuntimeMode::Portable,
            controller_root.path().into(),
            controller_root.join("config"),
            controller_root.join("logs"),
            controller_root.join("cache"),
            None,
        );
        let startup = crate::app_shell::AppShellStartup::prepare(&runtime);
        let controller =
            cx.new(|cx| crate::app_shell::DesktopController::new(runtime, startup, cx));
        controller.update(&mut cx, |controller, cx| {
            for _ in 0..workspace_count {
                controller
                    .open_workspace(zzclawterm_core::OpenWorkspaceRequest::default(), cx)
                    .unwrap();
            }
        });
        if workspace_count > 0 {
            app.update(&mut cx, |app, _| {
                app.desktop_controller = Some(controller.downgrade())
            });
        }

        let shutdown_requests = Rc::new(Cell::new(0));
        let observed = Rc::clone(&shutdown_requests);
        let _subscription = cx.update(|cx| {
            cx.subscribe(&app, move |_, event, _| {
                if matches!(event, AppLifecycleEvent::ShutdownRequested) {
                    observed.set(observed.get() + 1);
                }
            })
        });

        let window = cx.update(|cx| {
            cx.open_window_sync(
                WindowOptions {
                    is_minimizable: minimizable,
                    ..Default::default()
                },
                |window, cx| {
                    let content = cx.new(|_| EmptyView);
                    cx.new(|cx| zzclawterm_ui::zzclaw_root(content, window, cx))
                },
            )
            .unwrap()
        });
        cx.update_window(window.into(), |_, window, cx| {
            app.update(cx, |app, cx| match request {
                CloseRequest::Window => app.handle_window_close_request(window, cx),
                CloseRequest::ExplicitQuit => {
                    app.handle_window_close_request_with_count(0, window, cx)
                }
            });
        })
        .unwrap();
        cx.run_until_parked();
        let confirming = cx.read(|cx| app.read(cx).session.dialog_should_quit_after_close_all());
        (shutdown_requests.get(), confirming)
    }

    #[test]
    fn window_close_respects_session_confirmation_regardless_of_minimize_support() {
        for count in [0, 1, 2] {
            for minimizable in [true, false] {
                assert_eq!(
                    close_request_outcome(count, true, minimizable, CloseRequest::Window),
                    (0, true)
                );
                assert_eq!(
                    close_request_outcome(count, false, minimizable, CloseRequest::Window),
                    (1, false)
                );
            }
        }
    }

    #[test]
    fn explicit_quit_with_no_remaining_sessions_requests_shutdown() {
        for count in [1, 2] {
            assert_eq!(
                close_request_outcome(count, true, true, CloseRequest::ExplicitQuit),
                (1, false)
            );
        }
    }

    #[test]
    fn interrupted_close_report_reflects_actual_results() {
        let all_closed = InterruptedCloseReport {
            closed: 2,
            ..Default::default()
        };
        assert_eq!(
            all_closed.status_text().as_deref(),
            Some("closed all interrupted sessions")
        );

        let pending = InterruptedCloseReport {
            closed: 1,
            submitted: 1,
            ..Default::default()
        };
        assert_eq!(
            pending.status_text().as_deref(),
            Some("closed 1 interrupted session(s); 1 close(s) pending")
        );

        let failed = InterruptedCloseReport {
            closed: 1,
            failed: 1,
            ..Default::default()
        };
        assert_eq!(
            failed.status_text().as_deref(),
            Some("closed 1 interrupted session(s); 1 failed to close")
        );

        let all_failed = InterruptedCloseReport {
            failed: 1,
            ..Default::default()
        };
        assert_eq!(all_failed.status_text(), None);
    }
}
