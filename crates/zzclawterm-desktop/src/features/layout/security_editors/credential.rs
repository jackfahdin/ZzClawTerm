mod account_picker;

use rust_i18n::t;

use std::borrow::Cow;

use gpui::{Context, IntoElement, KeyDownEvent, div, prelude::*, rgb};
use zzclawterm_core::models::credentials::CredentialAuthSource;
use zzclawterm_core::validate_prompt_regex;
use zzclawterm_ui::ZzClawSelectOption;

use crate::features::{ZzClawTermApp, text_inputs::TextInputSetup};
use crate::models::SecurityCredentialEditorState;

use super::super::view_helpers::security_editor_field;

impl ZzClawTermApp {
    pub(in crate::features) fn security_credential_editor_view(
        &mut self,
        editor: SecurityCredentialEditorState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let palette = self.theme_palette();
        // A stored secret is never shown, so the box says so in its
        // placeholder rather than standing a row of bullets in for it.
        let password_placeholder = if editor.has_password {
            t!("credentialManager.passwordUnchanged")
        } else {
            Cow::Borrowed("")
        };
        let username_regex_valid = editor.username_prompt_regex.trim().is_empty()
            || validate_prompt_regex(&editor.username_prompt_regex);
        let password_regex_valid = editor.password_prompt_regex.trim().is_empty()
            || validate_prompt_regex(&editor.password_prompt_regex);
        let source_options = vec![
            ZzClawSelectOption::new("direct", t!("credentialManager.sourceDirect").to_string()),
            ZzClawSelectOption::new("account", t!("credentialManager.sourceAccount").to_string()),
        ];
        let source_value = match &editor.auth_source {
            CredentialAuthSource::Direct => "direct",
            CredentialAuthSource::Account | CredentialAuthSource::AccountGroup => "account",
            CredentialAuthSource::Unsupported(_) => "unsupported",
        };
        let auth_fields = if editor.auth_source.is_direct() {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(security_editor_field(
                    self,
                    "cred-user",
                    t!("credentialManager.usernameLabel"),
                    editor.username.clone(),
                    TextInputSetup::default(),
                    cx,
                ))
                .child(security_editor_field(
                    self,
                    "cred-pass",
                    t!("credentialManager.passwordLabel"),
                    editor.password.expose_secret().to_owned(),
                    TextInputSetup {
                        placeholder: password_placeholder.into(),
                        masked: true,
                        kind: zzclawterm_ui::ZzClawInputKind::NewPassword,
                        multi_line: false,
                        submit_on_enter: false,
                        code: false,
                    },
                    cx,
                ))
        } else {
            self.credential_account_picker(&editor, cx)
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .track_focus(self.security.credential_editor_focus())
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_security_credential_editor_key_down(event, window, cx);
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().flex_1().child(t!("credentialManager.enabled")))
                    .child(
                        zzclawterm_ui::ZzClawSwitch::new("security-cred-enabled")
                            .checked(editor.enabled)
                            .disabled(self.security.editor_busy())
                            .tooltip(t!("credentialManager.enabled"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_security_credential_enabled(cx);
                            })),
                    ),
            )
            .child(security_editor_field(
                self,
                "cred-name",
                t!("credentialManager.nameLabel"),
                editor.name.clone(),
                TextInputSetup::default(),
                cx,
            ))
            .child(div().text_xs().child(t!("credentialManager.authSource")))
            .child(div().w_full().child(self.form_select_control(
                "security-credential-source",
                source_options,
                Some(source_value.to_string()),
                self.security.editor_busy(),
                cx,
            )))
            .child(auth_fields)
            .child(security_editor_field(
                self,
                "cred-user-re",
                t!("credentialManager.promptRegexLabel"),
                editor.username_prompt_regex.clone(),
                TextInputSetup::default(),
                cx,
            ))
            .when(!username_regex_valid, |this| {
                this.child(
                    div()
                        .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
                        .text_color(rgb(palette.danger))
                        .child(t!("credentialManager.invalidRegex")),
                )
            })
            .child(security_editor_field(
                self,
                "cred-pass-re",
                t!("credentialManager.passwordRegexLabel"),
                editor.password_prompt_regex.clone(),
                TextInputSetup::default(),
                cx,
            ))
            .when(!password_regex_valid, |this| {
                this.child(
                    div()
                        .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
                        .text_color(rgb(palette.danger))
                        .child(t!("credentialManager.invalidRegex")),
                )
            })
            .when_some(editor.error.clone(), |this, error| {
                this.child(
                    div()
                        .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
                        .text_color(rgb(palette.danger))
                        .child(error),
                )
            })
    }
}
