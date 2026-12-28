//! Permissions for tools offered to one embedded external-agent profile.

use super::ExternalAgentProfile;
use crate::ai::AgentCommandExecutionMode;
use crate::ai::AiPermissionMode;
use serde::{Deserialize, Serialize};
use zzclawterm_mcp_protocol::tool;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    Deny,
    Ask,
    Smart,
    Allow,
}

impl Rule {
    pub fn command_mode(self) -> Option<AgentCommandExecutionMode> {
        match self {
            Self::Deny => None,
            Self::Ask => Some(AgentCommandExecutionMode::ConfirmEach),
            Self::Smart => Some(AgentCommandExecutionMode::Smart),
            Self::Allow => Some(AgentCommandExecutionMode::Auto),
        }
    }

    pub fn permission_mode(self) -> AiPermissionMode {
        match self {
            Self::Deny => AiPermissionMode::Observer,
            Self::Ask => AiPermissionMode::Confirm,
            Self::Smart => AiPermissionMode::Auto,
            Self::Allow => AiPermissionMode::FullAccess,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Commands,
    Output,
    StopJobs,
    OpenSessions,
    ReadFiles,
    ChangeFiles,
    DeleteFiles,
}

impl Operation {
    pub const ALL: [Self; 7] = [
        Self::Commands,
        Self::Output,
        Self::StopJobs,
        Self::OpenSessions,
        Self::ReadFiles,
        Self::ChangeFiles,
        Self::DeleteFiles,
    ];

    pub fn for_tool(name: &str) -> Option<Self> {
        Some(match name {
            tool::TERMINAL_START | tool::TERMINAL_EXECUTE => Self::Commands,
            tool::TERMINAL_RECENT_OUTPUT | tool::OUTPUT_READ => Self::Output,
            tool::TERMINAL_STOP => Self::StopJobs,
            tool::SESSION_OPEN => Self::OpenSessions,
            tool::SFTP_HOME
            | tool::SFTP_LIST
            | tool::SFTP_STAT
            | tool::SFTP_READ_TEXT
            | tool::SFTP_READ_IMAGE => Self::ReadFiles,
            tool::SFTP_WRITE_TEXT | tool::SFTP_MKDIR | tool::SFTP_RENAME | tool::SFTP_CHMOD => {
                Self::ChangeFiles
            }
            tool::SFTP_DELETE => Self::DeleteFiles,
            // Metadata, owned-job polling and public-only transfers keep host rules.
            _ => return None,
        })
    }

    pub fn rules(self) -> &'static [Rule] {
        match self {
            Self::Commands | Self::ChangeFiles => {
                &[Rule::Deny, Rule::Ask, Rule::Smart, Rule::Allow]
            }
            _ => &[Rule::Deny, Rule::Ask, Rule::Allow],
        }
    }
}

/// The persisted rule set for one external agent profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentPermissions {
    pub commands: Rule,
    pub output: Rule,
    pub stop_jobs: Rule,
    pub open_sessions: Rule,
    pub read_files: Rule,
    pub change_files: Rule,
    pub delete_files: Rule,
}

impl AgentPermissions {
    pub const fn preset(mode: &AiPermissionMode) -> Self {
        match mode {
            AiPermissionMode::Observer => Self {
                output: Rule::Ask,
                read_files: Rule::Ask,
                ..Self::uniform(Rule::Deny)
            },
            AiPermissionMode::Confirm => Self::uniform(Rule::Ask),
            AiPermissionMode::Auto => Self {
                commands: Rule::Smart,
                change_files: Rule::Smart,
                delete_files: Rule::Ask,
                ..Self::uniform(Rule::Allow)
            },
            AiPermissionMode::FullAccess => Self::uniform(Rule::Allow),
        }
    }

    const fn uniform(rule: Rule) -> Self {
        Self {
            commands: rule,
            output: rule,
            stop_jobs: rule,
            open_sessions: rule,
            read_files: rule,
            change_files: rule,
            delete_files: rule,
        }
    }

    pub fn matching_preset(self) -> Option<AiPermissionMode> {
        [
            AiPermissionMode::Observer,
            AiPermissionMode::Confirm,
            AiPermissionMode::Auto,
            AiPermissionMode::FullAccess,
        ]
        .into_iter()
        .find(|mode| self == Self::preset(mode))
    }

    pub fn rule(self, operation: Operation) -> Rule {
        match operation {
            Operation::Commands => self.commands,
            Operation::Output => self.output,
            Operation::StopJobs => self.stop_jobs,
            Operation::OpenSessions => self.open_sessions,
            Operation::ReadFiles => self.read_files,
            Operation::ChangeFiles => self.change_files,
            Operation::DeleteFiles => self.delete_files,
        }
    }

    pub fn set(&mut self, operation: Operation, rule: Rule) {
        if !operation.rules().contains(&rule) {
            return;
        }
        match operation {
            Operation::Commands => self.commands = rule,
            Operation::Output => self.output = rule,
            Operation::StopJobs => self.stop_jobs = rule,
            Operation::OpenSessions => self.open_sessions = rule,
            Operation::ReadFiles => self.read_files = rule,
            Operation::ChangeFiles => self.change_files = rule,
            Operation::DeleteFiles => self.delete_files = rule,
        }
    }

    pub fn requires_confirmation(self, previous: Self) -> bool {
        self != previous
            && (self == Self::preset(&AiPermissionMode::FullAccess)
                || [
                    Operation::Commands,
                    Operation::ChangeFiles,
                    Operation::DeleteFiles,
                ]
                .into_iter()
                .any(|op| self.rule(op) == Rule::Allow && previous.rule(op) != Rule::Allow))
    }
}

impl ExternalAgentProfile {
    pub fn permissions(&self, shared: &AiPermissionMode) -> AgentPermissions {
        // The shared Observer restriction always wins over a profile override.
        if *shared == AiPermissionMode::Observer {
            return AgentPermissions::preset(shared);
        }
        self.tool_permissions
            .unwrap_or_else(|| AgentPermissions::preset(shared))
    }
}

#[cfg(test)]
mod tests {
    use super::{AgentPermissions, Operation, Rule};
    use crate::ai::AiPermissionMode;
    use crate::ai::external_agents::ExternalAgentProfile;

    use zzclawterm_mcp_protocol::{MCP_TOOL_REGISTRY, tool, transfers};

    #[test]
    fn every_agent_operation_has_an_explicit_policy_category() {
        for entry in MCP_TOOL_REGISTRY {
            let host_only = matches!(
                entry.tool,
                tool::GET_ENVIRONMENT
                    | tool::CONNECTION_LIST
                    | tool::SESSION_GET
                    | tool::TERMINAL_POLL
            ) || transfers::is_transfer_tool(entry.tool);
            assert_eq!(
                Operation::for_tool(entry.tool).is_none(),
                host_only,
                "{}",
                entry.tool
            );
        }
        assert_eq!(
            Operation::for_tool(tool::SFTP_LIST),
            Some(Operation::ReadFiles)
        );
        assert_eq!(
            Operation::for_tool(tool::SFTP_DELETE),
            Some(Operation::DeleteFiles)
        );
    }

    #[test]
    fn presets_cover_every_profile_operation() {
        let profile = ExternalAgentProfile::new("one".into(), "codex");
        for mode in [
            AiPermissionMode::Observer,
            AiPermissionMode::Confirm,
            AiPermissionMode::Auto,
            AiPermissionMode::FullAccess,
        ] {
            let permissions = profile.permissions(&mode);
            assert_eq!(permissions.matching_preset(), Some(mode));
            for operation in Operation::ALL {
                assert!(operation.rules().contains(&permissions.rule(operation)));
            }
        }
    }

    #[test]
    fn custom_rules_are_serializable_and_escalations_require_confirmation() {
        let mut permissions = AgentPermissions::preset(&AiPermissionMode::Confirm);
        permissions.set(Operation::ReadFiles, Rule::Allow);
        permissions.set(Operation::DeleteFiles, Rule::Allow);
        let profile = ExternalAgentProfile {
            tool_permissions: Some(permissions),
            ..ExternalAgentProfile::new("one".into(), "codex")
        };
        let restored: ExternalAgentProfile =
            serde_json::from_value(serde_json::to_value(profile).unwrap()).unwrap();
        assert_eq!(
            restored.permissions(&AiPermissionMode::Confirm),
            permissions
        );
        assert!(
            permissions.requires_confirmation(AgentPermissions::preset(&AiPermissionMode::Confirm))
        );
        assert!(
            !permissions
                .requires_confirmation(AgentPermissions::preset(&AiPermissionMode::FullAccess))
        );
    }
}
