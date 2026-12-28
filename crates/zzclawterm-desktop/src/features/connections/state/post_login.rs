//! Editor-owned rule fields. Indices are scoped to a single layout; structural
//! changes discard the old subscriptions before installing the new ones.
use super::ConnectionFeatureState;
use crate::features::ZzClawTermApp;
use crate::models::{ConnectionEditorState, ConnectionKindTab, PostLoginStepDraft};
use gpui::{AppContext, Context};
use zzclawterm_core::{
    PostLoginCandidate, PostLoginMatchMode, PostLoginSend, PostLoginStep,
    models::connection::validation::MAX_POST_LOGIN_CANDIDATES, terminal_macro::MAX_STEPS,
};
use zzclawterm_ui::{ZzClawInputEvent, ZzClawInputState};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::features) enum LoginField {
    Timeout(usize),
    Pattern(usize, usize),
    Literal(usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::features) enum SendKind {
    Text,
    Password,
    Otp,
}

impl SendKind {
    pub(in crate::features) fn of(send: &PostLoginSend) -> Self {
        match send {
            PostLoginSend::Literal(_) => Self::Text,
            PostLoginSend::Password { .. } => Self::Password,
            PostLoginSend::Otp { .. } => Self::Otp,
        }
    }
}

#[derive(Clone)]
pub(in crate::features) enum LoginEdit {
    Interactive(bool),
    AddStep,
    RemoveStep(usize),
    MoveStep(usize, usize),
    Optional(usize, bool),
    AddBranch(usize),
    RemoveBranch(usize, usize),
    MoveBranch(usize, usize, usize),
    Match(usize, usize, PostLoginMatchMode),
    Send(usize, usize, SendKind),
    Credential(usize, usize, PostLoginSend),
    Enter(usize, usize, bool),
    Escapes(usize, usize, bool),
}

fn blank_step() -> PostLoginStepDraft {
    PostLoginStep {
        candidates: vec![PostLoginCandidate::default()],
        ..Default::default()
    }
    .into()
}

fn update(draft: &mut ConnectionEditorState, edit: LoginEdit) -> Option<bool> {
    use LoginEdit as Edit;
    let steps = &mut draft.post_login_steps;
    let mut rebuild = true;
    match edit {
        Edit::Interactive(active) => {
            if draft.post_login_interactive_enabled == active
                || (draft.kind == ConnectionKindTab::Mosh && active)
            {
                return None;
            }
            draft.post_login_interactive_enabled = active;
            if active && steps.is_empty() {
                steps.push(blank_step());
            }
        }
        Edit::AddStep if steps.len() < MAX_STEPS => steps.push(blank_step()),
        Edit::RemoveStep(i) if steps.len() > 1 && i < steps.len() => {
            steps.remove(i);
        }
        Edit::MoveStep(i, j) if i < steps.len() && j < steps.len() => steps.swap(i, j),
        Edit::Optional(i, value) => {
            steps.get_mut(i)?.optional = value;
            rebuild = false;
        }
        Edit::AddBranch(i) => {
            let step = steps.get_mut(i)?;
            if step.candidates.len() >= MAX_POST_LOGIN_CANDIDATES
                || step
                    .candidates
                    .iter()
                    .any(|c| c.match_mode == PostLoginMatchMode::Immediate)
            {
                return None;
            }
            step.candidates.push(PostLoginCandidate::default());
        }
        Edit::RemoveBranch(i, j) => {
            let candidates = &mut steps.get_mut(i)?.candidates;
            if candidates.len() <= 1 || j >= candidates.len() {
                return None;
            }
            candidates.remove(j);
        }
        Edit::MoveBranch(i, j, k) => {
            let candidates = &mut steps.get_mut(i)?.candidates;
            if j >= candidates.len() || k >= candidates.len() {
                return None;
            }
            candidates.swap(j, k);
        }
        Edit::Match(i, j, mode) => {
            let candidates = &mut steps.get_mut(i)?.candidates;
            if mode == PostLoginMatchMode::Immediate && candidates.len() != 1 {
                return None;
            }
            let candidate = candidates.get_mut(j)?;
            if candidate.match_mode == mode {
                return None;
            }
            candidate.match_mode = mode;
        }
        Edit::Send(i, j, kind) => {
            let send = &mut steps.get_mut(i)?.candidates.get_mut(j)?.send;
            if SendKind::of(send) == kind {
                return None;
            }
            *send = match kind {
                SendKind::Text => PostLoginSend::default(),
                SendKind::Password => PostLoginSend::Password {
                    credential_id: String::new(),
                    account_id: None,
                },
                SendKind::Otp => PostLoginSend::Otp {
                    otp_id: String::new(),
                },
            };
        }
        Edit::Credential(i, j, target) => {
            let send = &mut steps.get_mut(i)?.candidates.get_mut(j)?.send;
            if matches!(target, PostLoginSend::Literal(_))
                || SendKind::of(send) != SendKind::of(&target)
            {
                return None;
            }
            *send = target;
            rebuild = false;
        }
        Edit::Enter(i, j, value) => {
            steps.get_mut(i)?.candidates.get_mut(j)?.append_enter = value;
            rebuild = false;
        }
        Edit::Escapes(i, j, value) => {
            steps.get_mut(i)?.candidates.get_mut(j)?.interpret_escapes = value;
            rebuild = false;
        }
        _ => return None,
    }
    draft.field_errors.clear();
    draft.error = None;
    Some(rebuild)
}

impl ConnectionFeatureState {
    pub(super) fn build_login_fields(&mut self, cx: &mut Context<ZzClawTermApp>) {
        self.editor.post_login_fields.clear();
        self.editor.post_login_field_subscriptions.clear();
        let Some(draft) = self.editor.draft.as_ref() else {
            return;
        };
        for (i, step) in draft.post_login_steps.iter().enumerate().take(MAX_STEPS) {
            let mut fields = vec![(
                LoginField::Timeout(i),
                step.timeout_ms.clone(),
                "dialog.postLoginTimeout",
            )];
            for (j, candidate) in step
                .candidates
                .iter()
                .enumerate()
                .take(MAX_POST_LOGIN_CANDIDATES)
            {
                if candidate.match_mode != PostLoginMatchMode::Immediate {
                    let placeholder = if candidate.match_mode == PostLoginMatchMode::Regex {
                        "dialog.postLoginRegexPlaceholder"
                    } else {
                        "dialog.postLoginPatternPlaceholder"
                    };
                    fields.push((
                        LoginField::Pattern(i, j),
                        candidate.pattern.clone(),
                        placeholder,
                    ));
                }
                if let PostLoginSend::Literal(text) = &candidate.send {
                    fields.push((
                        LoginField::Literal(i, j),
                        text.clone(),
                        "dialog.postLoginSendPlaceholder",
                    ));
                }
            }
            for (field, value, placeholder) in fields {
                let entity = cx.new(|cx| {
                    ZzClawInputState::new(cx, value)
                        .placeholder(rust_i18n::t!(placeholder).into_owned())
                });
                let subscription =
                    cx.subscribe(&entity, move |app: &mut ZzClawTermApp, _, event, cx| {
                        if let ZzClawInputEvent::Changed(text) = event
                            && app
                                .connection_state
                                .update_login_field(field, text.clone())
                                .is_some()
                        {
                            cx.notify();
                        }
                    });
                self.editor.post_login_fields.insert(field, entity);
                self.editor
                    .post_login_field_subscriptions
                    .push(subscription);
            }
        }
    }

    fn update_login_field(&mut self, field: LoginField, text: String) -> Option<()> {
        if self.editor_save_in_flight() {
            return None;
        }
        let draft = self.editor.draft.as_mut()?;
        let steps = &mut draft.post_login_steps;
        match field {
            LoginField::Timeout(i) => steps.get_mut(i)?.timeout_ms = text,
            LoginField::Pattern(i, j) => steps.get_mut(i)?.candidates.get_mut(j)?.pattern = text,
            LoginField::Literal(i, j) => {
                let PostLoginSend::Literal(value) =
                    &mut steps.get_mut(i)?.candidates.get_mut(j)?.send
                else {
                    return None;
                };
                *value = text;
            }
        }
        draft.field_errors.clear();
        draft.error = None;
        Some(())
    }
}

impl ZzClawTermApp {
    pub(in crate::features) fn edit_login_rule(&mut self, edit: LoginEdit, cx: &mut Context<Self>) {
        if self.connection_state.editor_save_in_flight() {
            return;
        }
        let Some(draft) = self.connection_state.editor.draft.as_mut() else {
            return;
        };
        if let Some(rebuild) = update(draft, edit) {
            if rebuild {
                self.forget_send_command_selects("connection-editor-login-");
                self.connection_state.build_login_fields(cx);
            }
            cx.notify();
        }
    }
}
