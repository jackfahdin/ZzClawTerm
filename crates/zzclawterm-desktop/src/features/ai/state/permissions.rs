use super::AiFeatureState;
use zzclawterm_core::ai::external_agents::{
    permissions::{AgentPermissions, Operation, Rule},
    profile_id, resolve_profile,
};
use zzclawterm_core::{AiAgentKind, AiPermissionMode};

/// Binds the permission editor to one profile revision and one shared policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::features::ai) struct ProfilePolicy {
    kind: AiAgentKind,
    revision: u64,
    pub current: AgentPermissions,
    pub locked: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub(in crate::features::ai) struct PermissionEdit {
    pub target: ProfilePolicy,
    pub next: AgentPermissions,
}

impl AiFeatureState {
    pub(in crate::features::ai) fn profile_policy(&self) -> Option<ProfilePolicy> {
        let kind = self.chat_agent_kind();
        let settings = self.settings_config();
        let profile = resolve_profile(settings, &kind)?;
        Some(ProfilePolicy {
            kind,
            revision: profile.revision,
            current: profile.permissions(&settings.external_agent_permission_mode),
            locked: settings.external_agent_permission_mode == AiPermissionMode::Observer,
        })
    }

    pub(in crate::features::ai) fn can_edit_policy(&self, target: &ProfilePolicy) -> bool {
        !target.locked
            && !self.chat_or_agent_is_running()
            && self.profile_policy().as_ref() == Some(target)
    }

    pub(in crate::features::ai) fn begin_permission_edit(&mut self, target: ProfilePolicy) {
        if self.panel.execution_menu_open && self.can_edit_policy(&target) {
            self.panel.permission_edit = Some(PermissionEdit {
                next: target.current,
                target,
            });
        }
    }

    pub(in crate::features::ai) fn permission_edit(&self) -> Option<&PermissionEdit> {
        self.panel
            .permission_edit
            .as_ref()
            .filter(|draft| self.panel.execution_menu_open && self.can_edit_policy(&draft.target))
    }

    pub(in crate::features::ai) fn edit_permission_rule(
        &mut self,
        target: &ProfilePolicy,
        operation: Operation,
        rule: Rule,
    ) {
        if let Some(draft) = self.panel.permission_edit.as_mut()
            && &draft.target == target
        {
            draft.next.set(operation, rule);
        }
    }

    pub(in crate::features::ai) fn apply_profile_permissions(
        &mut self,
        change: &PermissionEdit,
        confirmed: bool,
    ) -> bool {
        if !self.can_edit_policy(&change.target)
            || (!confirmed && change.next.requires_confirmation(change.target.current))
        {
            return false;
        }
        let Some(id) = profile_id(&change.target.kind) else {
            return false;
        };
        let Some(profile) = self
            .settings
            .config
            .external_agents
            .iter_mut()
            .flatten()
            .find(|profile| profile.id == id && profile.revision == change.target.revision)
        else {
            return false;
        };
        profile.tool_permissions = Some(change.next);
        self.close_execution_menu();
        true
    }
}
