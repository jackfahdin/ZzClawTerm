use crate::features::ZzClawTermApp;
use crate::features::runtime_jobs::await_blocking_job;
use crate::features::shell::status::shell_status;
use crate::features::terminal::credential_autofill::PENDING_PASSWORD_TTL_MS;
use crate::features::terminal::credential_autofill::detection::credential_autofill_prompt_text_from_visible;
use crate::models::{
    CredentialAutofillAction, CredentialAutofillMatchEvent, CredentialAutofillTarget,
    PendingCredentialAutofill, credential_autofill_action, credential_autofill_target_display_name,
};
use gpui::Context;
use std::time::{SystemTime, UNIX_EPOCH};
use zzclawterm_core::CredentialPromptKind;
use zzclawterm_store::{StoreDomain, store_request};

impl ZzClawTermApp {
    pub(in crate::features) fn credential_access_stamp(&self) -> (u64, u64) {
        (
            self.store_blocking_client().credential_generation(),
            self.security.credential_access_generation(),
        )
    }
    pub(super) fn sync_credential_authorization(&mut self, cx: &mut Context<Self>) -> bool {
        let stamp = self.credential_access_stamp();
        let changed = self
            .terminal
            .assist
            .credential_access_stamp
            .is_some_and(|previous| previous != stamp);
        if changed {
            self.cancel_credential_autofill(cx);
        }
        self.terminal.assist.credential_access_stamp = Some(stamp);
        !changed
    }
    pub(in crate::features) fn now_unix_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0)
    }
    pub(in crate::features) fn cancel_credential_autofill(&mut self, cx: &mut Context<Self>) {
        if self.terminal.assist.cancel_credential_autofill() {
            cx.notify();
        }
    }
    pub(super) fn apply_credential_autofill_match_event(
        &mut self,
        event: CredentialAutofillMatchEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.sync_credential_authorization(cx) {
            return false;
        }
        if !self.credential_autofill_enabled()
            || self
                .terminal
                .assist
                .credential_autofill_pending_request
                .as_ref()
                != Some(&event.key)
        {
            return false;
        }
        self.terminal.assist.credential_autofill_pending_request = None;
        if self.session.active_id() != Some(event.key.session_id.as_str()) {
            return false;
        }
        if credential_autofill_prompt_text_from_visible(
            &self.terminal.assist.credential_autofill_buffer,
        ) != event.key.prompt_text
        {
            return false;
        }

        match credential_autofill_action(&event.outcome) {
            CredentialAutofillAction::Send { target, kind } => {
                self.terminal.assist.credential_autofill_pending = None;
                self.terminal.assist.credential_autofill_buffer.clear();
                self.terminal
                    .assist
                    .remember_credential_prompt(kind, &event.key.prompt_text);
                self.send_credential_value(&target, kind, &event.key.session_id, cx);
                true
            }
            CredentialAutofillAction::Suggest {
                kind,
                matches,
                clear_pending,
            } => {
                if clear_pending {
                    self.terminal.assist.credential_autofill_pending = None;
                }
                // Nothing is sent here: a suggestion is an offer, and
                // `select_credential_suggestion` is the single place that fills
                // one, behind a user action.
                self.show_credential_panel(kind, matches, event.key.prompt_text, cx);
                true
            }
            CredentialAutofillAction::None { clear_pending } => {
                if clear_pending {
                    self.terminal.assist.credential_autofill_pending = None;
                }
                false
            }
        }
    }
    pub(super) fn send_credential_input(&mut self, bytes: Vec<u8>, cx: &mut Context<Self>) -> bool {
        if self
            .session
            .active_id()
            .is_some_and(|id| self.script_owns_terminal(id))
        {
            return false;
        }
        // Credential fills must never enter sync fanout, history, or recording,
        // even when terminal output has not identified a sensitive prompt.
        if !self.send_sensitive_input_to_active_session(bytes, cx) {
            return false;
        }
        self.terminal.assist.credential_prompt_awaiting_output = true;
        true
    }
    pub(super) fn send_credential_value(
        &mut self,
        target: &CredentialAutofillTarget,
        kind: CredentialPromptKind,
        session_id: &str,
        cx: &mut Context<Self>,
    ) {
        if !self.sync_credential_authorization(cx) {
            return;
        }
        if !self.credential_autofill_enabled() || session_id.is_empty() {
            return;
        }
        if self.session.is_disconnected(session_id) {
            self.shell.set_operation(shell_status!(
                "terminalStatus.sessionDisconnectedReconnectBeforeFillingCredentials",
                Ready
            ));
            cx.notify();
            return;
        }
        if self.session.active_id() != Some(session_id) {
            self.activate_session_id_with_surface_sync(session_id, cx);
        }
        let generation = self.terminal.assist.credential_autofill_generation;
        let access_stamp = self.credential_access_stamp();
        // A click may race the detection tick. Never renew authorization if
        // the frame has already moved beyond the offered prompt.
        self.sync_credential_autofill_from_active_snapshot(cx);
        if !self
            .terminal
            .assist
            .credential_fill_is_current(self.credential_autofill_enabled(), generation)
        {
            self.shell
                .set_operation(shell_status!("terminalStatus.promptChanged", Ready));
            cx.notify();
            return;
        }
        let credential_name = credential_autofill_target_display_name(target);
        match (kind, target) {
            // The matcher never offers an OTP entry for a username prompt.
            (CredentialPromptKind::Username, CredentialAutofillTarget::Otp(_)) => {}
            (kind, CredentialAutofillTarget::Vault(credential)) => {
                let expected = credential.clone();
                let candidate = credential.candidate_key();
                let closure_name = credential_name.clone();
                let session_id = session_id.to_string();
                let submitted = self.submit_store_request(
                    0,
                    store_request(StoreDomain::Security, move |store| {
                        store.resolve_credential_input(&expected, kind)
                    }),
                    move |this, event, cx| {
                        this.sync_credential_autofill_from_active_snapshot(cx);
                        if this.credential_access_stamp() != access_stamp
                            || !this.terminal.assist.credential_fill_is_current(
                                this.credential_autofill_enabled(),
                                generation,
                            )
                        {
                            this.shell
                                .set_operation(shell_status!("terminalStatus.promptChanged", Ready));
                            cx.notify();
                            return;
                        }
                        if this.session.active_id() != Some(session_id.as_str()) {
                            this.shell.set_status(
                                rust_i18n::t!("terminalStatus.credentialFillCancelledBecauseTheActiveSessionChanged").into_owned()
                                    .to_string(),
                            );
                            cx.notify();
                            return;
                        }
                        if this.session.is_disconnected(&session_id) {
                            this.shell.set_status(
                                rust_i18n::t!("terminalStatus.sessionDisconnectedReconnectBeforeFillingCredentials").into_owned()
                                    .to_string(),
                            );
                            cx.notify();
                            return;
                        }
                        match event.outcome {
                            Ok(Some(mut password)) => {
                                password.expose_secret_mut().push('\r');
                                if this
                                    .send_credential_input(password.into_secret().into_bytes(), cx)
                                {
                                    if kind == CredentialPromptKind::Username {
                                        this.terminal.assist.credential_autofill_pending =
                                            Some(PendingCredentialAutofill {
                                                session_id: session_id.clone(),
                                                candidate: candidate.clone(),
                                                expires_at_ms: Self::now_unix_ms()
                                                    .saturating_add(PENDING_PASSWORD_TTL_MS),
                                            });
                                    }
                                    this.shell.set_operation(if kind == CredentialPromptKind::Username {
                                        shell_status!("terminalStatus.usernameFilled", Ready, name = closure_name)
                                    } else {
                                        shell_status!("terminalStatus.passwordFilled", Ready, name = closure_name)
                                    });
                                }
                            }
                            Ok(None) => this
                                .shell
                                .set_operation(shell_status!("terminalStatus.credentialWasNotFound", Attention, closure_name = closure_name)),
                            Err(error) => this.shell.set_operation(shell_status!("terminalStatus.failedToLoadCredential", Attention, closure_name = closure_name, error = error)),
                        }
                        cx.notify();
                    },
                    cx,
                );
                if submitted {
                    self.shell.set_operation(shell_status!(
                        "terminalStatus.loadingPasswordFrom",
                        Running,
                        credential_name = credential_name
                    ));
                }
            }
            (CredentialPromptKind::Password, CredentialAutofillTarget::Otp(otp)) => {
                let otp_id = otp.id.clone();
                let session_id = session_id.to_string();
                let provider = self.session.otp_provider();
                let submit = move |this: &mut Self| {
                    let provider = provider.clone();
                    let otp_id = otp_id.clone();
                    this.blocking_jobs
                        .submit_task("credential-autofill-otp", move |_| {
                            provider.preview_otp_code(&otp_id)
                        })
                };
                let mut task = submit(self);
                self.shell.set_operation(shell_status!(
                    "terminalStatus.generating",
                    Running,
                    name = credential_name
                ));
                cx.spawn(async move |this, cx| {
                    // Refresh an expired TOTP without renewing the original
                    // authorization. HOTP consumes a counter and never retries.
                    for attempt in 0..3 {
                        let result = await_blocking_job(task).await.and_then(|result| result);
                        let retry = this
                            .update(cx, |this, cx| {
                                this.sync_credential_autofill_from_active_snapshot(cx);
                                if this.credential_access_stamp() != access_stamp
                                    || !this.terminal.assist.credential_fill_is_current(
                                        this.credential_autofill_enabled(),
                                        generation,
                                    )
                                    || this.session.active_id() != Some(session_id.as_str())
                                    || this.session.is_disconnected(&session_id)
                                {
                                    this.shell.set_operation(shell_status!(
                                        "terminalStatus.sessionChanged",
                                        Ready
                                    ));
                                    cx.notify();
                                    return None;
                                }
                                match result {
                                    Ok(Some(preview)) => {
                                        if !preview.is_current_at(Self::now_unix_ms() / 1000) {
                                            if attempt < 2 {
                                                return Some(submit(this));
                                            }
                                            this.shell.set_status(
                                                rust_i18n::t!("terminalStatus.otpExpired")
                                                    .into_owned()
                                                    .to_string(),
                                            );
                                            this.terminal.assist.credential_autofill_recent = None;
                                            this.terminal
                                                .assist
                                                .credential_autofill_detection_pending = true;
                                            cx.notify();
                                            return None;
                                        }
                                        let mut payload = preview.code.into_bytes();
                                        payload.push(b'\r');
                                        if this.send_credential_input(payload, cx) {
                                            this.shell.set_operation(shell_status!(
                                                "terminalStatus.filledOtp",
                                                Ready,
                                                name = credential_name
                                            ));
                                        }
                                    }
                                    Ok(None) => this.shell.set_operation(shell_status!(
                                        "terminalStatus.otpMissing",
                                        Attention,
                                        name = credential_name
                                    )),
                                    Err(error) => this.shell.set_operation(shell_status!(
                                        "terminalStatus.otpFailed",
                                        Attention,
                                        name = credential_name,
                                        error = error
                                    )),
                                }
                                cx.notify();
                                None
                            })
                            .ok()
                            .flatten();
                        let Some(next) = retry else {
                            break;
                        };
                        task = next;
                    }
                })
                .detach();
            }
        }
        cx.notify();
    }
    pub(in crate::features) fn apply_selected_credential_suggestion(
        &mut self,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.credential_autofill_enabled() {
            return false;
        }
        let Some(state) = self.terminal.assist.credential_suggestions.clone() else {
            return false;
        };
        let Some(index) = state.selected_index else {
            return false;
        };
        let Some(target) = state.matches.get(index).cloned() else {
            return false;
        };
        self.select_credential_suggestion(target, cx);
        true
    }
}
