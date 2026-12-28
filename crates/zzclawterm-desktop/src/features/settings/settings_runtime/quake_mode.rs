use crate::features::ZzClawTermApp;
use crate::platform::global_shortcut::GlobalShortcutError;
use gpui::Context;
use rust_i18n::t;

impl ZzClawTermApp {
    pub(crate) fn report_quake_error(
        &mut self,
        error: GlobalShortcutError,
        cx: &mut Context<Self>,
    ) {
        let message = t!(error.message_key()).to_string();
        self.settings.update_store_status(message.clone(), false);
        self.shell.set_status(message.clone());
        self.notify_operation(
            "quake-mode",
            zzclawterm_ui::notification::ZzClawNotificationKind::Warning,
            message,
            cx,
        );
        self.request_settings_panel_refresh(cx);
        cx.notify();
    }
}

impl GlobalShortcutError {
    pub(in crate::features) fn message_key(self) -> &'static str {
        match self {
            Self::Unsupported => "settings.quakeUnsupported",
            Self::Invalid => "settings.quakeInvalid",
            Self::Conflict => "settings.quakeConflict",
            Self::Failed => "settings.quakeFailed",
        }
    }
}
