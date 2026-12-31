//! Command history/suggestion runtime and quick command runtime.

pub(in crate::features) mod automation;
mod command_runtime;
pub(in crate::features) mod completion_runtime;
mod quick_command_runtime;
mod runtime_state;
pub(in crate::features) mod staged;
pub(in crate::features) mod state;
pub(in crate::features) mod terminal_macros;
pub(in crate::features) mod terminal_scripts;
pub(in crate::features) mod terminal_triggers;

pub(in crate::features) use quick_command_runtime::{
    QUICK_COMMAND_COLOR_OPTIONS, quick_command_category_label,
    quick_command_sort_mode_from_setting, quick_command_view_mode_from_setting,
};
pub(in crate::features) use state::{
    CommandFeatureInit, CommandFeatureState, CompletionSessionTransfer, QuickCommandDropPosition,
    QuickCommandDropTarget, QuickCommandFeatureFocus,
};

use crate::features::ZzClawTermApp;
use crate::features::shell::status::shell_status;
impl ZzClawTermApp {
    pub(in crate::features) fn refresh_command_shortcuts(&mut self) {
        let keys = self.settings.summary().keybindings.clone();
        let commands = self.commands.quick_commands().to_vec();
        let macros = self.commands.macros.catalog.clone();
        self.commands
            .shortcut_registry
            .rebuild(&commands, &macros, &keys);
        if self.commands.shortcut_registry.disabled_count() > 0 {
            self.shell.set_operation(shell_status!(
                "quickCommands.status.shortcutConflict",
                Attention
            ));
        }
    }
    pub(in crate::features) fn replace_terminal_macro_catalog(
        &mut self,
        catalog: zzclawterm_core::terminal_macro::MacroCatalog,
    ) {
        let triggers_changed = !self
            .commands
            .macros
            .catalog
            .macros
            .iter()
            .filter(|doc| doc.is_trigger())
            .eq(catalog.macros.iter().filter(|doc| doc.is_trigger()));
        self.commands.macros.catalog = catalog;
        self.refresh_command_shortcuts();
        if triggers_changed {
            self.reconcile_terminal_triggers();
        }
    }
}
