use crate::models::QuickCommandImportPathPromptKind;

impl QuickCommandImportPathPromptKind {
    /// i18n key for the native file picker's prompt. The picker is OS chrome the
    /// user reads, so it has to be localized; resolving happens at the call site,
    /// which owns `tr`.
    fn prompt_label_key(self) -> &'static str {
        match self {
            Self::ZzClawTermJson => "quickCommands.importPromptZzClawTermJson",
            Self::WindTermQuickbar => "quickCommands.importPromptWindTerm",
            Self::XshellXts => "quickCommands.importPromptXshell",
        }
    }

    fn selecting_status(self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::ZzClawTermJson => rust_i18n::t!("quickCommands.selectingCommandJson"),
            Self::WindTermQuickbar => rust_i18n::t!("quickCommands.selectingWindTermQuickbar"),
            Self::XshellXts => rust_i18n::t!("quickCommands.selectingXshellQuickButtons"),
        }
    }
}

mod dialog;
mod sources;
