use gpui::{
    Context, Div, FontWeight, SharedString, div,
    prelude::{FluentBuilder, ParentElement, Styled},
    px, rgb,
};
use rust_i18n::t;
use zzclawterm_core::{
    PostLoginCandidate, PostLoginMatchMode as Match, PostLoginSend as Send,
    models::connection::validation::MAX_POST_LOGIN_CANDIDATES, terminal_macro::MAX_STEPS,
};
use zzclawterm_ui::{
    ZzClawButton, ZzClawCheckbox, ZzClawIconButton, ZzClawInputShell, ZzClawSelect,
    ZzClawSelectOption, ZzClawTabItem, ZzClawTabs,
};

use super::super::super::list::{
    ConnectionEditorFields, editor_field, editor_stepper_field, editor_switch_row,
};
use super::{ConnectionEditorSectionContext, ssh::ssh_advanced_content};
use crate::features::{
    ZzClawTermApp,
    connections::{
        ConnectionEditorToggle,
        state::post_login::{LoginEdit as Edit, LoginField, SendKind},
    },
};
use crate::models::{
    ConnectionEditorField, ConnectionEditorState, ConnectionKindTab, PostLoginStepDraft,
};

impl ZzClawTermApp {
    pub(super) fn populate_login_fields(
        &mut self,
        editor: &ConnectionEditorState,
        fields: &mut ConnectionEditorFields,
        cx: &mut Context<Self>,
    ) {
        fields
            .post_login_fields
            .clone_from(self.connection_state.editor_post_login_fields());
        let mut passwords = None;
        let mut tokens = None;
        let label = |name: String, username: String| {
            if username.is_empty() {
                name
            } else {
                format!("{name} ({username})")
            }
        };
        for (i, step) in editor.post_login_steps.iter().enumerate().take(MAX_STEPS) {
            for (j, candidate) in step
                .candidates
                .iter()
                .enumerate()
                .take(MAX_POST_LOGIN_CANDIDATES)
            {
                let options = match &candidate.send {
                    Send::Literal(_) => continue,
                    Send::Password { .. } => passwords.get_or_insert_with(|| {
                        self.security
                            .credentials()
                            .iter()
                            .flat_map(|entry| entry.prompt_candidates(self.security.passwords()))
                            .filter(|item| item.enabled && item.has_password)
                            .map(|item| {
                                let reference = Send::Password {
                                    credential_id: item.id,
                                    account_id: item.account_id,
                                };
                                ZzClawSelectOption::new(
                                    credential_key(&reference),
                                    label(item.name, item.username),
                                )
                            })
                            .collect::<Vec<_>>()
                    }),
                    Send::Otp { .. } => tokens.get_or_insert_with(|| {
                        self.security
                            .otp_entries()
                            .iter()
                            .filter(|entry| entry.has_secret)
                            .map(|entry| {
                                let reference = Send::Otp {
                                    otp_id: entry.id.clone(),
                                };
                                ZzClawSelectOption::new(
                                    credential_key(&reference),
                                    label(entry.issuer.clone(), entry.username.clone()),
                                )
                            })
                            .collect::<Vec<_>>()
                    }),
                };
                if !options.is_empty() {
                    let select = self.select_entity(
                        format!("connection-editor-login-{i}-{j}"),
                        options.clone(),
                        Some(credential_key(&candidate.send)),
                        false,
                        cx,
                    );
                    select.update(cx, |select, cx| {
                        let placeholder = if matches!(candidate.send, Send::Otp { .. }) {
                            t!("dialog.selectOtp")
                        } else {
                            t!("dialog.selectPassword")
                        };
                        select.set_placeholder(placeholder, cx);
                        select.set_searchable(true, cx);
                    });
                    fields.post_login_selects.insert((i, j), select);
                }
            }
        }
    }
}

// Preserve arbitrary IDs without treating separators inside imported IDs as delimiters.
fn credential_key(target: &Send) -> String {
    serde_json::to_string(target).expect("login reference")
}

pub(super) fn section(
    section: ConnectionEditorSectionContext<'_>,
    cx: &mut Context<ZzClawTermApp>,
) -> Div {
    let ConnectionEditorSectionContext {
        editor,
        palette,
        fields,
        ..
    } = section;
    let mut content = div().flex().flex_col().gap_3().child(editor_switch_row(
        palette,
        "connection-editor-post-login",
        t!("dialog.enabled"),
        editor.post_login_enabled,
        cx.listener(|this, _, _, cx| {
            this.toggle_connection_editor_flag(ConnectionEditorToggle::PostLogin, cx)
        }),
    ));
    if editor.post_login_enabled {
        if editor.kind != ConnectionKindTab::Mosh || editor.post_login_interactive_enabled {
            content = content.child(
                ZzClawTabs::new("connection-editor-login-mode")
                    .item(ZzClawTabItem::new(t!("dialog.postLoginModeCommand")))
                    .item(
                        ZzClawTabItem::new(t!("dialog.postLoginModeInteractive"))
                            .disabled(editor.kind == ConnectionKindTab::Mosh),
                    )
                    .selected_index(usize::from(editor.post_login_interactive_enabled))
                    .on_select(cx.listener(|this, index: &usize, _, cx| {
                        this.edit_login_rule(Edit::Interactive(*index == 1), cx)
                    })),
            );
        }
        if editor.post_login_interactive_enabled {
            for (i, step) in editor.post_login_steps.iter().enumerate().take(MAX_STEPS) {
                content = content.child(step_card(section, i, step, cx));
            }
            content = content.child(
                ZzClawButton::new("post-login-add-step", t!("dialog.postLoginAddStep"))
                    .icon("icons/plus.svg")
                    .disabled(editor.post_login_steps.len() >= MAX_STEPS)
                    .on_click(
                        cx.listener(|this, _, _, cx| this.edit_login_rule(Edit::AddStep, cx)),
                    ),
            );
        } else {
            content = content
                .child(editor_field(
                    palette,
                    t!("dialog.postLoginCommandContent"),
                    ConnectionEditorField::PostLoginCommand,
                    fields,
                    cx,
                ))
                .child(editor_switch_row(
                    palette,
                    "connection-editor-post-login-escapes",
                    t!("dialog.interpretEscapes"),
                    editor.post_login_interpret_escapes,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_connection_editor_flag(
                            ConnectionEditorToggle::PostLoginInterpretEscapes,
                            cx,
                        )
                    }),
                ))
                .child(hint(section, t!("dialog.escapeHint")));
        }
        content = content.child(editor_stepper_field(
            palette,
            t!("dialog.postLoginDelay"),
            ConnectionEditorField::PostLoginDelay,
            fields,
            cx,
        ));
    }
    div().flex().flex_col().gap_3().child(ssh_advanced_content(
        palette,
        t!("dialog.postLoginCommand"),
        if editor.post_login_enabled && editor.post_login_interactive_enabled {
            t!("dialog.postLoginStepHint")
        } else if editor.kind == ConnectionKindTab::Local {
            t!("dialog.localPostLoginCommandDesc")
        } else {
            t!("dialog.postLoginCommandDesc")
        },
        content,
    ))
}

fn hint(section: ConnectionEditorSectionContext<'_>, label: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(rgb(section.palette.text_muted))
        .child(label.into())
}

fn order_buttons(
    id: String,
    previous: Option<Edit>,
    next: Option<Edit>,
    remove: Option<Edit>,
    step: bool,
    cx: &mut Context<ZzClawTermApp>,
) -> Div {
    let mut buttons = div().flex().flex_none().items_center().gap_1();
    for (name, icon, label, edit) in [
        ("up", "icons/chevron-up.svg", t!("dialog.moveUp"), previous),
        (
            "down",
            "icons/chevron-down.svg",
            t!("dialog.moveDown"),
            next,
        ),
        (
            "remove",
            "icons/trash.svg",
            if step {
                t!("dialog.postLoginRemoveStep")
            } else {
                t!("dialog.postLoginRemoveCandidate")
            },
            remove,
        ),
    ] {
        buttons = buttons.child(
            ZzClawIconButton::new(format!("{id}-{name}"), icon)
                .size(px(24.))
                .tooltip(label)
                .disabled(edit.is_none())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(edit) = edit.as_ref() {
                        this.edit_login_rule(edit.clone(), cx);
                    }
                })),
        );
    }
    buttons
}

fn input(section: ConnectionEditorSectionContext<'_>, field: LoginField) -> Div {
    let mut row = div()
        .min_w_0()
        .w_full()
        .h(px(section.fields.control_height));
    if let Some(input) = section.fields.post_login_field(field) {
        row = row.child(ZzClawInputShell::new(
            format!("post-login-{field:?}"),
            &input,
        ));
    }
    row
}

fn step_card(
    section: ConnectionEditorSectionContext<'_>,
    i: usize,
    step: &PostLoginStepDraft,
    cx: &mut Context<ZzClawTermApp>,
) -> Div {
    let palette = section.palette;
    let len = section.editor.post_login_steps.len();
    let immediate = step
        .candidates
        .iter()
        .any(|item| item.match_mode == Match::Immediate);
    let mut card = div()
        .min_w_0()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .p_3()
        .rounded_md()
        .border_1()
        .border_color(rgb(palette.border))
        .bg(rgb(palette.surface))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight(600.))
                        .text_color(rgb(palette.text))
                        .child(format!("{} {}", t!("dialog.postLoginStep"), i + 1)),
                )
                .child(order_buttons(
                    format!("post-login-step-{i}"),
                    i.checked_sub(1).map(|k| Edit::MoveStep(i, k)),
                    (i + 1 < len).then_some(Edit::MoveStep(i, i + 1)),
                    (len > 1).then_some(Edit::RemoveStep(i)),
                    true,
                    cx,
                )),
        );
    if !immediate {
        card = card
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(hint(section, t!("dialog.postLoginTimeout")))
                    .child(
                        div()
                            .w(px(102.))
                            .child(input(section, LoginField::Timeout(i))),
                    )
                    .child(
                        ZzClawCheckbox::new(format!("post-login-optional-{i}"))
                            .label(t!("dialog.postLoginOptional"))
                            .checked(step.optional)
                            .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                this.edit_login_rule(Edit::Optional(i, *checked), cx);
                            })),
                    ),
            )
            .when(step.optional, |card| {
                card.child(hint(section, t!("dialog.postLoginOptionalHint")))
            });
    }
    for (j, candidate) in step
        .candidates
        .iter()
        .enumerate()
        .take(MAX_POST_LOGIN_CANDIDATES)
    {
        card = card.child(branch(section, i, j, candidate, cx));
    }
    card.when(
        !immediate && step.candidates.len() < MAX_POST_LOGIN_CANDIDATES,
        |card| {
            card.child(
                div().flex().child(
                    ZzClawButton::new(
                        format!("post-login-branch-add-{i}"),
                        t!("dialog.postLoginAddBranch"),
                    )
                    .small()
                    .icon("icons/plus.svg")
                    .tooltip(t!("dialog.postLoginAddBranchHint"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_login_rule(Edit::AddBranch(i), cx)
                    })),
                ),
            )
        },
    )
}

fn branch(
    section: ConnectionEditorSectionContext<'_>,
    i: usize,
    j: usize,
    candidate: &PostLoginCandidate,
    cx: &mut Context<ZzClawTermApp>,
) -> Div {
    let count = section.editor.post_login_steps[i].candidates.len();
    let id = format!("post-login-branch-{i}-{j}");
    let mut panel = div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap_2()
        .border_t_1()
        .border_color(rgb(section.palette.border))
        .pt_2();
    if count > 1 {
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(hint(
                    section,
                    format!(
                        "{} {}",
                        if j == 0 {
                            t!("dialog.postLoginBranch")
                        } else {
                            t!("dialog.postLoginOrBranch")
                        },
                        j + 1
                    ),
                ))
                .child(order_buttons(
                    id.clone(),
                    j.checked_sub(1).map(|k| Edit::MoveBranch(i, j, k)),
                    (j + 1 < count).then_some(Edit::MoveBranch(i, j, j + 1)),
                    Some(Edit::RemoveBranch(i, j)),
                    false,
                    cx,
                )),
        );
    }
    let modes = [Match::Text, Match::Regex, Match::Immediate];
    let trigger = ZzClawTabs::new(format!("{id}-match"))
        .compact()
        .item(ZzClawTabItem::new(t!("dialog.postLoginMatchText")))
        .item(ZzClawTabItem::new(t!("dialog.postLoginMatchRegex")))
        .item(ZzClawTabItem::new(t!("dialog.postLoginMatchImmediate")).disabled(count > 1))
        .selected_index_if_visible(modes.iter().position(|mode| *mode == candidate.match_mode))
        .on_select(cx.listener(move |this, index: &usize, _, cx| {
            if let Some(mode) = modes.get(*index) {
                this.edit_login_rule(Edit::Match(i, j, *mode), cx);
            }
        }));
    panel = panel
        .child(option_row(
            section,
            t!("dialog.postLoginTriggerLabel"),
            trigger,
        ))
        .child(if candidate.match_mode == Match::Immediate {
            hint(section, t!("dialog.postLoginImmediateHint"))
        } else {
            input(section, LoginField::Pattern(i, j))
        });
    let kinds = [SendKind::Text, SendKind::Password, SendKind::Otp];
    let kind = SendKind::of(&candidate.send);
    let action = ZzClawTabs::new(format!("{id}-send"))
        .compact()
        .item(ZzClawTabItem::new(t!("dialog.postLoginSendText")))
        .item(ZzClawTabItem::new(t!("dialog.postLoginSendPassword")))
        .item(ZzClawTabItem::new(t!("dialog.postLoginSendOtp")))
        .selected_index_if_visible(kinds.iter().position(|target| *target == kind))
        .on_select(cx.listener(move |this, index: &usize, _, cx| {
            if let Some(kind) = kinds.get(*index) {
                this.edit_login_rule(Edit::Send(i, j, *kind), cx);
            }
        }));
    panel = panel.child(option_row(
        section,
        t!("dialog.postLoginActionLabel"),
        action,
    ));
    if kind == SendKind::Text {
        panel = panel.child(input(section, LoginField::Literal(i, j)));
    } else if let Some(entity) = section.fields.post_login_select((i, j)) {
        panel = panel.child(
            div()
                .w_full()
                .min_w_0()
                .h(px(section.fields.control_height))
                .child(ZzClawSelect::new(&entity)),
        );
    } else {
        panel = panel.child(hint(
            section,
            if kind == SendKind::Otp {
                t!("dialog.postLoginOtpHint")
            } else {
                t!("dialog.postLoginCredentialHint")
            },
        ));
    }
    panel.child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .child(
                ZzClawCheckbox::new(format!("{id}-enter"))
                    .label(t!("dialog.postLoginAppendEnter"))
                    .checked(candidate.append_enter)
                    .on_click(cx.listener(move |this, value: &bool, _, cx| {
                        this.edit_login_rule(Edit::Enter(i, j, *value), cx);
                    })),
            )
            .when(kind == SendKind::Text, |row| {
                row.child(
                    ZzClawCheckbox::new(format!("{id}-escape"))
                        .label(t!("dialog.interpretEscapes"))
                        .checked(candidate.interpret_escapes)
                        .on_click(cx.listener(move |this, value: &bool, _, cx| {
                            this.edit_login_rule(Edit::Escapes(i, j, *value), cx);
                        })),
                )
            }),
    )
}

fn option_row(
    section: ConnectionEditorSectionContext<'_>,
    label: impl Into<SharedString>,
    tabs: ZzClawTabs,
) -> Div {
    div()
        .flex()
        .min_w_0()
        .gap_2()
        .when(section.narrow, |row| row.flex_col())
        .when(!section.narrow, |row| row.items_center().flex_wrap())
        .child(hint(section, label))
        .child(tabs)
}
