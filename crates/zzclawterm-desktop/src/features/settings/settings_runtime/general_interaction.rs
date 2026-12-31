use gpui::Context;
use zzclawterm_core::AppSettingsSummary;
use zzclawterm_store::{StoreDomain, store_request};

use crate::features::ZzClawTermApp;
use crate::features::settings::SettingsPersistenceDomain;

#[derive(Clone, Copy)]
pub(in crate::features) enum SettingsSaveKind {
    Diagnostics,
    General,
    Interaction,
    ScreenLock,
    HostKey,
    Recording,
    Transfer,
    Terminal,
    QuickCommands,
    Appearance,
    UiLayout,
    HeaderStatus,
    Keybindings,
    FileExplorer,
}

impl SettingsSaveKind {
    fn domain(self) -> SettingsPersistenceDomain {
        match self {
            Self::Diagnostics => SettingsPersistenceDomain::Diagnostics,
            Self::General => SettingsPersistenceDomain::General,
            Self::Interaction => SettingsPersistenceDomain::Interaction,
            Self::ScreenLock => SettingsPersistenceDomain::ScreenLock,
            Self::HostKey => SettingsPersistenceDomain::HostKey,
            Self::Recording => SettingsPersistenceDomain::Recording,
            Self::Transfer => SettingsPersistenceDomain::Transfer,
            Self::Terminal => SettingsPersistenceDomain::Terminal,
            Self::QuickCommands => SettingsPersistenceDomain::QuickCommands,
            Self::Appearance => SettingsPersistenceDomain::Appearance,
            Self::UiLayout => SettingsPersistenceDomain::UiLayout,
            Self::HeaderStatus => SettingsPersistenceDomain::HeaderStatus,
            Self::Keybindings => SettingsPersistenceDomain::Keybindings,
            Self::FileExplorer => SettingsPersistenceDomain::FileExplorer,
        }
    }

    fn label(self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::Diagnostics => rust_i18n::t!("runtimeStatus.settingsLabelDiagnosticsSettings"),
            Self::General => rust_i18n::t!("runtimeStatus.settingsLabelGeneralSettings"),
            Self::Interaction => rust_i18n::t!("runtimeStatus.settingsLabelInteractionSettings"),
            Self::ScreenLock => rust_i18n::t!("runtimeStatus.settingsLabelScreenLockSettings"),
            Self::HostKey => rust_i18n::t!("runtimeStatus.settingsLabelHostKeyPolicy"),
            Self::Recording => rust_i18n::t!("runtimeStatus.settingsLabelRecordingSettings"),
            Self::Transfer => rust_i18n::t!("runtimeStatus.settingsLabelTransferSettings"),
            Self::Terminal => rust_i18n::t!("runtimeStatus.settingsLabelTerminalSettings"),
            Self::QuickCommands => {
                rust_i18n::t!("runtimeStatus.settingsLabelQuickCommandUiSettings")
            }
            Self::Appearance => rust_i18n::t!("runtimeStatus.settingsLabelAppearanceSettings"),
            Self::UiLayout => rust_i18n::t!("runtimeStatus.settingsLabelUiLayoutSettings"),
            Self::HeaderStatus => rust_i18n::t!("settings.headerStatusLabel"),
            Self::Keybindings => rust_i18n::t!("runtimeStatus.settingsLabelKeybindings"),
            Self::FileExplorer => rust_i18n::t!("runtimeStatus.settingsLabelFileExplorerSettings"),
        }
    }
}

impl ZzClawTermApp {
    pub(crate) fn publish_shared_settings(
        &self,
        settings: AppSettingsSummary,
        cx: &mut Context<Self>,
    ) {
        if let Some(controller) = self.desktop_controller.clone() {
            let source = self.workspace_id;
            cx.defer(move |cx| {
                let _ = controller.update(cx, |controller, cx| {
                    controller.publish_settings(source, settings, cx)
                });
            });
        }
    }

    pub(in crate::features) fn set_connection_type_visible(
        &mut self,
        kind: crate::models::ConnectionKindTab,
        visible: bool,
        cx: &mut Context<Self>,
    ) {
        if self.settings.set_connection_type_visible(kind, visible) {
            self.save_general_settings(cx);
        }
    }

    pub(in crate::features) fn move_connection_type(
        &mut self,
        kind: crate::models::ConnectionKindTab,
        down: bool,
        cx: &mut Context<Self>,
    ) {
        if self.settings.move_connection_type(kind, down) {
            self.save_general_settings(cx);
        }
    }

    pub(in crate::features) fn move_connection_type_to(
        &mut self,
        kind: crate::models::ConnectionKindTab,
        target_index: usize,
        cx: &mut Context<Self>,
    ) {
        if self.settings.move_connection_type_to(kind, target_index) {
            self.save_general_settings(cx);
        }
    }

    pub(in crate::features) fn reset_connection_type_layout(&mut self, cx: &mut Context<Self>) {
        self.settings.reset_connection_type_layout();
        self.save_general_settings(cx);
    }

    pub(in crate::features) fn update_ui_language(
        &mut self,
        language: &str,
        cx: &mut Context<Self>,
    ) {
        self.settings.set_language(language);
        self.save_general_settings(cx);
    }

    pub(in crate::features) fn set_startup_mode(
        &mut self,
        mode: zzclawterm_core::models::startup::StartupMode,
        cx: &mut Context<Self>,
    ) {
        self.settings.set_startup_mode(mode);
        self.save_general_settings(cx);
    }
    pub(in crate::features) fn set_startup_target(
        &mut self,
        index: usize,
        value: &str,
        cx: &mut Context<Self>,
    ) {
        let Some((kind, id)) = value.split_once(':') else {
            return;
        };
        let target = match kind {
            "connection" => zzclawterm_core::models::startup::StartupTarget::connection(id),
            "group" => zzclawterm_core::models::startup::StartupTarget::group(id),
            _ => return,
        };
        self.settings.set_startup_target(index, target);
        self.save_general_settings(cx);
    }
    pub(in crate::features) fn remove_startup_target(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        self.settings.remove_startup_target(index);
        self.save_general_settings(cx);
    }
    pub(in crate::features) fn move_startup_target(
        &mut self,
        index: usize,
        destination: usize,
        cx: &mut Context<Self>,
    ) {
        self.settings.move_startup_target(index, destination);
        self.save_general_settings(cx);
    }
    #[cfg(test)]
    pub(in crate::features) fn toggle_startup_restore(&mut self, cx: &mut Context<Self>) {
        self.settings.toggle_startup_restore();
        self.save_general_settings(cx);
    }

    pub(in crate::features) fn toggle_startup_restore_window_layout(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let restore_window_layout = self.settings.toggle_startup_restore_window_layout();
        self.save_general_settings(cx);
        if !restore_window_layout && !self.settings.has_settings_draft() {
            // Clear stored layouts when the user disables restore.
            self.submit_store_request(
                0,
                store_request(StoreDomain::Sessions, |store| {
                    store.save_terminal_window_layout(None)?;
                    store.save_workspace_pane_layout(None)
                }),
                |this, event, cx| {
                    if let Err(error) = event.outcome {
                        let message =
                            rust_i18n::t!("runtimeStatus.failedToClearSavedLayouts", error = error)
                                .into_owned();
                        this.settings.update_store_status(message.clone(), false);
                        this.shell.set_error(message);
                    }
                    cx.notify();
                },
                cx,
            );
        }
    }

    pub(in crate::features) fn toggle_confirm_on_close(&mut self, cx: &mut Context<Self>) {
        self.settings.toggle_confirm_on_close();
        self.save_general_settings(cx);
    }

    pub(in crate::features) fn set_launch_at_login(&mut self, cx: &mut Context<Self>) {
        if !crate::platform::launch_at_login_supported() {
            return;
        }
        let enabled = !self.settings.summary().launch_at_login;
        if self.settings.has_settings_draft() {
            self.settings.set_launch_at_login(enabled);
            self.save_general_settings(cx);
            return;
        }

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::platform::set_launch_at_login(enabled) })
                .await;
            let _ = this.update(cx, |app, cx| match result {
                Ok(()) => {
                    app.settings.set_launch_at_login(enabled);
                    app.save_general_settings(cx);
                }
                Err(error) => {
                    let message =
                        rust_i18n::t!("settings.launchAtLoginFailed", error = error.as_str())
                            .to_string();
                    app.settings.update_store_status(message.clone(), false);
                    app.shell.set_error(message);
                    app.request_settings_panel_refresh(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(in crate::features) fn reconcile_launch_at_login(&self, cx: &mut Context<Self>) {
        if !crate::platform::launch_at_login_supported() {
            return;
        }
        let enabled = self.settings.summary().launch_at_login;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::platform::set_launch_at_login(enabled) })
                .await;
            if let Err(error) = result {
                let _ = this.update(cx, |app, cx| {
                    let message =
                        rust_i18n::t!("settings.launchAtLoginFailed", error = error.as_str())
                            .to_string();
                    app.settings.update_store_status(message.clone(), false);
                    app.shell.set_error(message);
                    app.request_settings_panel_refresh(cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(in crate::features) fn set_diagnostics_level(
        &mut self,
        level: &'static str,
        cx: &mut Context<Self>,
    ) {
        if !self.settings.set_diagnostics_level(level) {
            return;
        }
        self.save_diagnostics_settings(cx);
    }

    pub(in crate::features) fn set_diagnostics_retention_days(
        &mut self,
        days: u32,
        cx: &mut Context<Self>,
    ) {
        if !self.settings.set_diagnostics_retention_days(days) {
            return;
        }
        self.save_diagnostics_settings(cx);
    }

    pub(in crate::features) fn set_diagnostics_log_shard_bytes(
        &mut self,
        bytes: u64,
        cx: &mut Context<Self>,
    ) {
        if !self.settings.set_diagnostics_log_shard_bytes(bytes) {
            return;
        }
        // The log layer reads this atomically, so new shards honour the new
        // budget without restarting the process.
        zzclawterm_core::diagnostics::set_log_shard_bytes(
            self.settings.summary().diagnostics_log_shard_bytes,
        );
        self.save_diagnostics_settings(cx);
    }

    pub(in crate::features) fn save_diagnostics_settings(&mut self, cx: &mut Context<Self>) {
        if self.defer_settings_domain_persistence(SettingsPersistenceDomain::Diagnostics, cx) {
            return;
        }
        self.queue_settings_save(SettingsSaveKind::Diagnostics, cx);
    }

    pub(in crate::features) fn save_general_settings(&mut self, cx: &mut Context<Self>) {
        if self.defer_settings_domain_persistence(SettingsPersistenceDomain::General, cx) {
            return;
        }
        self.queue_settings_save(SettingsSaveKind::General, cx);
    }

    pub(in crate::features) fn toggle_interaction_free_type(&mut self, cx: &mut Context<Self>) {
        self.settings.toggle_interaction_free_type();
        self.sync_terminal_free_type_policy();
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn sync_terminal_free_type_policy(&mut self) {
        if !self.settings.summary().interaction_free_type_enabled {
            self.terminal.clear_free_type_interactions();
        }
    }

    pub(in crate::features) fn toggle_interaction_copy_on_select(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.settings.toggle_interaction_copy_on_select();
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn toggle_interaction_copy_success_notification(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.settings.toggle_interaction_copy_success_notification();
        self.defer_connection_panel_snapshot_flush(cx);
        self.defer_ai_panel_snapshot_flush(cx);
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn toggle_osc52_clipboard_write(&mut self, cx: &mut Context<Self>) {
        self.settings.toggle_osc52_clipboard_write();
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn set_terminal_right_click_action(
        &mut self,
        action: zzclawterm_core::TerminalRightClickAction,
        cx: &mut Context<Self>,
    ) {
        self.settings.set_terminal_right_click_action(action);
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn toggle_disable_alternate_screen(&mut self, cx: &mut Context<Self>) {
        self.settings.toggle_disable_alternate_screen();
        self.sync_terminal_screen_policy();
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn sync_terminal_screen_policy(&self) {
        self.terminal.set_ignore_alternate_screen(
            self.settings.summary().interaction_disable_alternate_screen,
        );
    }

    pub(in crate::features) fn toggle_interaction_alternate_scroll(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.settings.toggle_interaction_alternate_scroll();
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn toggle_mouse_events_require_alt(&mut self, cx: &mut Context<Self>) {
        self.settings.toggle_mouse_events_require_alt();
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn toggle_terminal_zoom_enabled(&mut self, cx: &mut Context<Self>) {
        self.settings.toggle_terminal_zoom_enabled();
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn toggle_command_suggestions(&mut self, cx: &mut Context<Self>) {
        let suggestions_enabled = self.settings.toggle_command_suggestions();
        if !suggestions_enabled && !self.settings.has_settings_draft() {
            self.terminal.clear_command_tracking();
        }
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn toggle_open_new_connection_after_save(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.settings.toggle_open_new_connection_after_save();
        self.save_general_settings(cx);
    }

    pub(in crate::features) fn set_browser_max_live_tabs(
        &mut self,
        value: u32,
        cx: &mut Context<Self>,
    ) {
        self.settings.set_browser_max_live_tabs(value);
        self.save_general_settings(cx);
        cx.notify();
    }

    pub(in crate::features) fn toggle_credential_autofill(&mut self, cx: &mut Context<Self>) {
        let autofill_enabled = self.settings.toggle_credential_autofill();
        if !autofill_enabled {
            self.cancel_credential_autofill(cx);
        }
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn set_command_suggestion_min_chars(
        &mut self,
        value: u32,
        cx: &mut Context<Self>,
    ) {
        self.settings.set_command_suggestion_min_chars(value);
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn set_command_suggestion_max_chars(
        &mut self,
        value: u32,
        cx: &mut Context<Self>,
    ) {
        self.settings.set_command_suggestion_max_chars(value);
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn set_duplicate_session_command_delay(
        &mut self,
        value_ms: u32,
        cx: &mut Context<Self>,
    ) {
        self.settings.set_duplicate_session_command_delay(value_ms);
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn toggle_alt_as_meta(&mut self, cx: &mut Context<Self>) {
        self.settings.toggle_alt_as_meta();
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn set_interaction_encoding(
        &mut self,
        encoding: &'static str,
        cx: &mut Context<Self>,
    ) {
        self.settings.set_interaction_encoding(encoding);
        self.sync_terminal_encodings_from_settings();
        self.save_interaction_settings(cx);
    }

    /// Apply an edit from the word separators box.
    pub(in crate::features) fn apply_interaction_word_separators(
        &mut self,
        text: String,
        cx: &mut Context<Self>,
    ) {
        self.settings.set_interaction_word_separators(text);
        // Without this, a draft never marks the Interaction domain dirty: applying it
        // writes nothing and cancelling it silently restores the old separators.
        self.save_interaction_settings(cx);
    }

    pub(in crate::features) fn save_interaction_settings(&mut self, cx: &mut Context<Self>) {
        if self.defer_settings_domain_persistence(SettingsPersistenceDomain::Interaction, cx) {
            return;
        }
        self.queue_settings_save(SettingsSaveKind::Interaction, cx);
    }

    pub(in crate::features) fn toggle_startup_lock_enabled(&mut self, cx: &mut Context<Self>) {
        self.settings.toggle_startup_lock_enabled();
        self.save_screen_lock_settings(cx);
    }

    pub(in crate::features) fn toggle_idle_lock_enabled(&mut self, cx: &mut Context<Self>) {
        self.settings.toggle_idle_lock_enabled();
        self.request_idle_lock_refresh(cx);
        self.save_screen_lock_settings(cx);
    }

    pub(in crate::features) fn set_idle_lock_minutes(
        &mut self,
        value: u32,
        cx: &mut Context<Self>,
    ) {
        self.settings.set_idle_lock_minutes(value);
        self.request_idle_lock_refresh(cx);
        self.save_screen_lock_settings(cx);
    }

    pub(in crate::features) fn save_screen_lock_settings(&mut self, cx: &mut Context<Self>) {
        if self.defer_settings_domain_persistence(SettingsPersistenceDomain::ScreenLock, cx) {
            return;
        }
        self.queue_settings_save(SettingsSaveKind::ScreenLock, cx);
    }

    pub(in crate::features) fn queue_settings_save(
        &mut self,
        kind: SettingsSaveKind,
        cx: &mut Context<Self>,
    ) {
        if self.settings.has_settings_draft() && !matches!(kind, SettingsSaveKind::UiLayout) {
            self.settings.mark_draft_domain_dirty(kind.domain());
            self.settings.update_store_status(
                rust_i18n::t!("runtimeStatus.changesStaged", value1 = kind.label()).into_owned(),
                true,
            );
            self.request_settings_panel_refresh(cx);
            cx.notify();
            return;
        }
        let Some((generation, snapshot)) = self.settings.queue_persistence(kind.domain()) else {
            self.settings.update_store_status(
                rust_i18n::t!("runtimeStatus.changesQueued", value1 = kind.label()).into_owned(),
                false,
            );
            cx.notify();
            return;
        };
        self.submit_settings_save(kind, generation, snapshot, cx);
    }

    fn submit_settings_save(
        &mut self,
        kind: SettingsSaveKind,
        generation: u64,
        snapshot: AppSettingsSummary,
        cx: &mut Context<Self>,
    ) {
        if matches!(kind, SettingsSaveKind::UiLayout)
            && self
                .cloud_sync
                .operations
                .replacement_gate()
                .backup_layout_pending()
        {
            self.settings.invalidate_layout_persistence();
            self.shell.mark_ui_layout_persist_pending();
            return;
        }
        // Capture the window and both profile snapshots before entering the worker;
        // a mode switch while this write is queued cannot retarget the result.
        let workspace_ui = matches!(kind, SettingsSaveKind::UiLayout)
            .then(|| (self.workspace_id, self.capture_workspace_ui_state()));
        let operation = move |store: &zzclawterm_store::ConnectionStore| match kind {
            SettingsSaveKind::Diagnostics => store.save_diagnostics_settings(&snapshot),
            SettingsSaveKind::General => store.save_general_settings(&snapshot),
            SettingsSaveKind::Interaction => store.save_interaction_settings(&snapshot),
            SettingsSaveKind::ScreenLock => store.save_screen_lock_settings(&snapshot),
            SettingsSaveKind::HostKey => store.save_host_key_policy(&snapshot.host_key_policy),
            SettingsSaveKind::Recording => store.save_recording_settings(&snapshot),
            SettingsSaveKind::Transfer => store.save_transfer_settings(&snapshot),
            SettingsSaveKind::Terminal => store.save_terminal_settings(&snapshot),
            SettingsSaveKind::QuickCommands => store.save_quick_command_ui_settings(&snapshot),
            SettingsSaveKind::Appearance => store.save_appearance_settings(&snapshot),
            SettingsSaveKind::UiLayout => {
                let saved = store.save_workspace_layout_settings(&snapshot)?;
                if let Some((workspace_id, ui)) = workspace_ui {
                    store.save_workspace_ui_state(workspace_id, ui)?;
                }
                Ok(saved)
            }
            SettingsSaveKind::HeaderStatus => store.save_header_status_settings(&snapshot),
            SettingsSaveKind::Keybindings => store.save_keybindings(&snapshot.keybindings),
            SettingsSaveKind::FileExplorer => store.save_file_explorer_favorite_dirs(&snapshot),
        };
        let request = if matches!(kind, SettingsSaveKind::UiLayout) {
            store_request(StoreDomain::Settings, operation)
        } else {
            zzclawterm_store::store_mutation(StoreDomain::Settings, operation)
        };
        let task = match self.store_ui.try_submit(generation, request) {
            Ok(task) => task,
            Err(error) => {
                self.settings
                    .finish_persistence(kind.domain(), generation, false);
                self.shell
                    .set_operation(crate::features::shell::status::shell_status!(
                        "runtimeStatus.saveWasNotQueued",
                        Attention,
                        value1 = kind.label(),
                        error = error
                    ));
                self.settings
                    .update_store_status(self.shell.status().into_owned(), false);
                cx.notify();
                return;
            }
        };
        self.settings.update_store_status(
            rust_i18n::t!("runtimeStatus.saving", value1 = kind.label()).into_owned(),
            false,
        );
        cx.spawn(async move |this, cx| {
            let event = task.await;
            let _ = this.update(cx, |this, cx| {
                let succeeded = event.outcome.is_ok();
                let completion =
                    this.settings
                        .finish_persistence(kind.domain(), event.generation, succeeded);
                // Layout is already live. Reapplying a full store summary here
                // could roll back a draft or a newer, still-debouncing layout.
                if completion.apply_result
                    && !matches!(kind, SettingsSaveKind::UiLayout)
                    && let Ok(settings) = event.outcome.as_ref()
                {
                    // The header setter already applied its values. Its completion
                    // may arrive after a draft opens, so never reapply its snapshot.
                    if !matches!(kind, SettingsSaveKind::HeaderStatus) {
                        // A store reply contains every settings domain, including
                        // layout from before a newer panel change was debounced.
                        let mut settings = settings.clone();
                        super::draft::copy_workspace_state(&mut settings, this.settings.summary());
                        this.apply_gpui_settings(settings, cx);
                    }
                    this.publish_shared_settings(settings.clone(), cx);
                }
                if completion.report_result {
                    match event.outcome {
                        Ok(_) => {
                            this.shell.set_operation(
                                crate::features::shell::status::shell_status!(
                                    "runtimeStatus.saved",
                                    Ready,
                                    value1 = kind.label()
                                ),
                            );
                            this.settings
                                .update_store_status(this.shell.status().into_owned(), true);
                        }
                        Err(error) => {
                            this.shell.set_operation(
                                crate::features::shell::status::shell_status!(
                                    "runtimeStatus.saveFailed",
                                    Attention,
                                    value1 = kind.label(),
                                    error = error
                                ),
                            );
                            this.settings
                                .update_store_status(this.shell.status().into_owned(), false);
                        }
                    }
                }
                if let Some((generation, snapshot)) = completion.next {
                    this.submit_settings_save(kind, generation, snapshot, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
