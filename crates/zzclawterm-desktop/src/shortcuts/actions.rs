//! Semantic GPUI actions dispatched by the resolved ZzClawTerm keymap.

use gpui::actions;

actions!(
    zzclawterm_shortcuts,
    [
        TerminalCopy,
        TerminalCopyOrInterrupt,
        TerminalPaste,
        TerminalPasteSelected,
        TerminalFind,
        TerminalClear,
        TerminalClearAll,
        TerminalCommandPrevious,
        TerminalCommandNext,
        TerminalCommandSelect,
        FocusTerminalCommandNotes,
        ToggleTerminalCommandNotesPanel,
        TerminalSelectAll,
        TerminalLocalMode,
        ManageSyncGroups,
        ShowCommandSuggestions,
        ToggleRecording,
        NewSession,
        OpenNewSessionMenu,
        TemporarySshLink,
        QuickSwitch,
        NewLocalTerminal,
        CloseTab,
        NextTab,
        PreviousTab,
        NextTerminalGroup,
        PreviousTerminalGroup,
        DuplicateSession,
        MultiplexSsh,
        DuplicateSessionWithCommand,
        MultiplexSshWithCommand,
        ToggleLeftSidebar,
        ToggleRightSidebar,
        TogglePaneFocus,
        ToggleWorkspaceFocus,
        SetStandardLayout,
        SetCompactLayout,
        OpenLayoutMenu,
        ToggleNativeFullscreen,
        ToggleRdpFullscreen,
        ZoomIn,
        ZoomOut,
        ResetZoom,
        OpenSettings,
        OpenChat,
        ShowAllCommands,
        RenameFile,
        UploadFile,
        DownloadFiles,
        BrowserFillCredentials,
        CopySelectedConnections,
        LockScreen
    ]
);

#[derive(Clone, Debug, PartialEq, Eq, gpui::Action)]
#[action(namespace = zzclawterm_shortcuts, no_json)]
pub(crate) struct SwitchToTab {
    pub(crate) index: usize,
}
