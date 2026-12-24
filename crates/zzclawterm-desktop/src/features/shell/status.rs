use rust_i18n::t;
use std::borrow::Cow;

/// Keep operation arguments until display so language changes also update pending work.
#[derive(PartialEq, Eq)]
pub(in crate::features) enum ShellStatus {
    TerminalInput {
        action: InputAction,
        byte_count: usize,
        synced: usize,
        failed: usize,
    },
    Text(String),
    TerminalFocused,
    Localized {
        kind: StatusKind,
        key: &'static str,
        names: &'static [&'static str],
        values: Box<[String]>,
    },
    SavingConnection,
    SavingDefaults,
    RestoringTabs(usize),
    RestoredWindows,
    RestoredPanes,
    RestoredTabs,
    MissingConnection(String),
    UnsupportedTab {
        title: String,
        kind: String,
    },
    RestoredOpenTabs,
    RestoredWorkspace,
    RestoreFailed(String),
    RemoteFailed(String),
    ViewOnly,
    RdpReconnecting,
    VncReconnecting,
    PasswordFailed(String),
    RdpRetry {
        delay: std::time::Duration,
        attempt: u32,
        max: u32,
    },
    Resuming,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::features) enum InputAction {
    Sent,
    Pasted,
}

/// Only capture display arguments; resolve the message using the current locale.
macro_rules! shell_status {
    ($key:literal, $kind:ident $(($count:expr))? $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::features::shell::status::ShellStatus::Localized {
            kind: $crate::features::shell::status::StatusKind::$kind $(($count))?,
            key: $key,
            names: &[$(stringify!($name)),*],
            values: Box::new([$(( $value ).to_string()),*]),
        }
    };
}
pub(in crate::features) use shell_status;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::features) enum StatusKind {
    Ready,
    Running,
    Attention,
}

impl StatusKind {
    pub(in crate::features) fn from_failures(count: usize) -> Self {
        if count == 0 {
            Self::Ready
        } else {
            Self::Attention
        }
    }

    pub(super) fn label(self) -> String {
        match self {
            Self::Ready => t!("appShell.sessionReady"),
            Self::Running => t!("appShell.sessionRunning"),
            Self::Attention => t!("appShell.sessionAttention"),
        }
        .into_owned()
    }
}

impl ShellStatus {
    pub(in crate::features) fn kind(&self) -> StatusKind {
        match self {
            Self::Localized { kind, .. } => *kind,
            Self::TerminalInput { failed: 0, .. } | Self::TerminalFocused => StatusKind::Ready,
            Self::TerminalInput { .. } => StatusKind::Attention,
            // Preserve the existing classification only for legacy free-form callers.
            Self::Text(text) if text.starts_with("running") => StatusKind::Running,
            Self::Text(text) if text.contains("failed") || text.contains("error") => {
                StatusKind::Attention
            }
            Self::RestoreFailed(_)
            | Self::RemoteFailed(_)
            | Self::PasswordFailed(_)
            | Self::MissingConnection(_)
            | Self::UnsupportedTab { .. }
            | Self::ViewOnly => StatusKind::Attention,
            Self::SavingConnection
            | Self::SavingDefaults
            | Self::RestoringTabs(_)
            | Self::RdpReconnecting
            | Self::VncReconnecting
            | Self::RdpRetry { .. }
            | Self::Resuming => StatusKind::Running,
            Self::Text(_)
            | Self::RestoredWindows
            | Self::RestoredPanes
            | Self::RestoredTabs
            | Self::RestoredOpenTabs
            | Self::RestoredWorkspace => StatusKind::Ready,
        }
    }

    pub(in crate::features) fn message(&self, locale: &str) -> Cow<'_, str> {
        match self {
            Self::Text(text) => Cow::Borrowed(text),
            Self::TerminalInput {
                action,
                byte_count,
                synced,
                failed,
            } => match (action, *synced, *failed) {
                (InputAction::Sent, 0, 0) => t!(
                    "terminalStatus.sentBytes",
                    locale = locale,
                    byte_count = byte_count
                ),
                (InputAction::Pasted, 0, 0) => t!(
                    "terminalStatus.pastedBytes",
                    locale = locale,
                    byte_count = byte_count
                ),
                (InputAction::Sent, _, 0) => t!(
                    "terminalStatus.sentSynced",
                    locale = locale,
                    byte_count = byte_count,
                    synced = synced
                ),
                (InputAction::Pasted, _, 0) => t!(
                    "terminalStatus.pastedSynced",
                    locale = locale,
                    byte_count = byte_count,
                    synced = synced
                ),
                (InputAction::Sent, _, _) => t!(
                    "terminalStatus.sentPartial",
                    locale = locale,
                    byte_count = byte_count,
                    synced = synced,
                    failed = failed
                ),
                (InputAction::Pasted, _, _) => t!(
                    "terminalStatus.pastedPartial",
                    locale = locale,
                    byte_count = byte_count,
                    synced = synced,
                    failed = failed
                ),
            },
            Self::TerminalFocused => t!("terminalStatus.focused", locale = locale),
            Self::Localized {
                key, names, values, ..
            } => {
                let template = t!(*key, locale = locale);
                if names.is_empty() {
                    template
                } else {
                    Cow::Owned(rust_i18n::replace_patterns(&template, names, values))
                }
            }
            Self::SavingConnection => t!("dialog.savingConnection", locale = locale),
            Self::SavingDefaults => t!("dialog.savingDefaultSessionSettings", locale = locale),
            Self::RestoringTabs(count) => t!(
                "settings.restoringWorkspaceTabs",
                locale = locale,
                count = count
            ),
            Self::RestoredWindows => t!("settings.restoredWindowLayout", locale = locale),
            Self::RestoredPanes => t!("settings.restoredPaneLayout", locale = locale),
            Self::RestoredTabs => t!("settings.restoredTabs", locale = locale),
            Self::MissingConnection(id) => t!(
                "settings.restoreSkippedMissingConnection",
                locale = locale,
                id = id
            ),
            Self::UnsupportedTab { title, kind } => t!(
                "settings.restoreSkippedUnsupportedTab",
                locale = locale,
                title = title,
                kind = kind
            ),
            Self::RestoredOpenTabs => {
                t!("settings.restoredPaneLayoutFromOpenTabs", locale = locale)
            }
            Self::RestoredWorkspace => t!("settings.restoredWorkspacePaneLayout", locale = locale),
            Self::RestoreFailed(error) => t!(
                "settings.restorePaneLayoutFailed",
                locale = locale,
                error = error
            ),
            Self::RemoteFailed(error) => t!(
                "remoteDesktop.connectionFailedDetail",
                locale = locale,
                error = error
            ),
            Self::ViewOnly => t!("remoteDesktop.viewOnlyNoInput", locale = locale),
            Self::RdpReconnecting => t!("remoteDesktop.rdpReconnecting", locale = locale),
            Self::VncReconnecting => t!("remoteDesktop.vncReconnecting", locale = locale),
            Self::PasswordFailed(error) => t!(
                "remoteDesktop.reconnectPasswordFailed",
                locale = locale,
                error = error
            ),
            Self::RdpRetry {
                delay,
                attempt,
                max,
            } => t!(
                "remoteDesktop.rdpReconnectingIn",
                locale = locale,
                seconds = format!("{:.1}", delay.as_secs_f32()),
                attempt = attempt,
                max = max
            ),
            Self::Resuming => t!("remoteDesktop.reconnectingAfterSleep", locale = locale),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{InputAction, ShellStatus, StatusKind};

    #[test]
    fn input_summary_tracks_partial_failure_without_parsing_display_text() {
        crate::preload_i18n().unwrap();
        for (action, verb) in [(InputAction::Sent, "sent"), (InputAction::Pasted, "pasted")] {
            for (synced, failed) in [(0, 0), (2, 0), (0, 3), (2, 3)] {
                let status = ShellStatus::TerminalInput {
                    action,
                    byte_count: 16,
                    synced,
                    failed,
                };
                assert_eq!(status.kind() == StatusKind::Attention, failed > 0);
                assert_eq!(
                    status.message("en"),
                    zzclawterm_core::terminal_input_fanout_status(verb, 16, synced, failed)
                );
                assert!(status.message("zh-CN").contains("16"));
                assert_ne!(status.message("zh-CN"), status.message("en"));
            }
        }
    }

    #[test]
    fn message_parameters_are_preserved_and_do_not_decide_severity() {
        crate::preload_i18n().unwrap();
        let message =
            super::shell_status!("settings.shortcutStaged", Ready, name = "error %{name}");
        assert_eq!(message.kind(), StatusKind::Ready);
        assert_eq!(message.message("en"), "Shortcut staged: error %{name}");
        assert_eq!(message.message("zh-CN"), "已暂存快捷键：error %{name}");
    }

    #[test]
    fn localized_status_preserves_severity_and_arguments_across_languages() {
        crate::preload_i18n().unwrap();
        let status = ShellStatus::RemoteFailed("timeout".into());
        assert_eq!(status.kind(), StatusKind::Attention);
        assert_eq!(
            status.message("en"),
            "Remote Desktop connection failed: timeout"
        );
        assert_eq!(status.message("zh-CN"), "远程桌面连接失败：timeout");
        assert_eq!(
            ShellStatus::RestoreFailed("timeout".into()).kind(),
            StatusKind::Attention
        );
        let retry = ShellStatus::RdpRetry {
            delay: std::time::Duration::from_millis(1500),
            attempt: 2,
            max: 5,
        };
        assert_eq!(retry.kind(), StatusKind::Running);
        assert_eq!(
            retry.message("en"),
            "RDP reconnecting in 1.5s (attempt 2/5)"
        );
        assert_eq!(ShellStatus::RestoredTabs.kind(), StatusKind::Ready);
    }
}
