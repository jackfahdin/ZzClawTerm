use crate::features::ZzClawTermApp;
use crate::platform::global_shortcut::{self, GlobalShortcutError};
use crate::shortcuts::{ResolvedKeymap, ShortcutBinding, keystroke_to_hotkey_string};
use gpui::{Context, Focusable, Keystroke, Window};
use rust_i18n::t;

impl ZzClawTermApp {
    pub(in crate::features) fn record_quake_hotkey(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if key.key != "escape" || key.modifiers != gpui::Modifiers::default() {
            let Some(value) = keystroke_to_hotkey_string(key) else {
                return;
            };
            if let Err(error) = global_shortcut::validate(&value) {
                self.report_quake_error(error, cx);
                return;
            }
            if self.quake_key_conflicts(&value) {
                self.report_quake_error(GlobalShortcutError::Conflict, cx);
                return;
            }
            self.settings.stage_quake_hotkey(value);
            self.save_general_settings(cx);
        }
        let focus = self.settings_panel.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        self.request_settings_panel_refresh(cx);
    }

    pub(super) fn quake_key_conflicts(&self, value: &str) -> bool {
        let Ok(binding) = ShortcutBinding::parse(value) else {
            return false;
        };
        let keymap = ResolvedKeymap::resolve(&self.settings.summary().keybindings);
        if keymap.conflicts_with_global(&binding) {
            return true;
        }
        self.commands
            .quick_commands()
            .iter()
            .filter_map(|command| command.shortcut.as_deref())
            .chain(
                self.commands
                    .macros
                    .catalog
                    .macros
                    .iter()
                    .filter(|document| document.version != 2)
                    .filter_map(|document| document.shortcut.as_deref()),
            )
            .filter_map(|raw| ShortcutBinding::parse(raw).ok())
            .any(|other| binding.chords().iter().any(|chord| other.contains(chord)))
    }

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
