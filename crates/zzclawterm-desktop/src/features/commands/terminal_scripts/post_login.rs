//! Capture the initial prompt before transport events are claimed. Starting
//! the interpreter additionally requires a registered session and (for SSH)
//! confirmation that the server granted a terminal, not just SFTP.
use gpui::Context;
use zzclawterm_core::{
    ConnectionPostLogin, PostLoginSend,
    automation::{
        SessionHandle,
        stream::{StreamEndReason, StreamId},
    },
    models::ssh_runtime::SshRuntimeMode,
    terminal_macro::TerminalMacro,
    uuid,
};
use zzclawterm_terminal_runtime::frame::OutputStreamSubscription;

use super::{ScriptBindings, ScriptLease, ScriptTarget};
use crate::features::{ZzClawTermApp, shell::status::shell_status};
use crate::models::{CredentialAutofillTarget, OtpPromptTarget, SessionLaunchConfig};

pub(super) struct PendingLogin {
    stream: StreamId,
    output: OutputStreamSubscription,
    scheduled: bool,
}

impl ZzClawTermApp {
    pub(in crate::features) fn prepare_interactive_login(
        &mut self,
        request: &str,
        session: &str,
        launch: &SessionLaunchConfig,
        has_startup: bool,
    ) {
        self.cancel_pending_login(session);
        if has_startup
            || self.security.screen_locked()
            || self.commands.scripts.starts.contains_key(request)
            || self.script_owns_terminal(session)
            || launch.interactive_post_login().is_none()
        {
            return;
        }
        let stream = StreamId(self.next_script_operation());
        self.terminal.ensure_script_output(
            session,
            launch.encoding().unwrap_or("UTF-8"),
            self.terminal_scrollback_line_limit(),
        );
        let output = self
            .terminal
            .attach_script_output(session.to_owned(), stream);
        self.commands.scripts.login_streams.insert(
            session.to_owned(),
            PendingLogin {
                stream,
                output,
                scheduled: false,
            },
        );
    }

    pub(in crate::features) fn cancel_pending_login(&mut self, session: &str) {
        if let Some(pending) = self.commands.scripts.login_streams.remove(session) {
            self.terminal.detach_script_output(
                session.to_owned(),
                pending.stream,
                StreamEndReason::Detached,
            );
        }
    }

    pub(in crate::features) fn schedule_interactive_login(
        &mut self,
        session: &str,
        cx: &mut Context<Self>,
    ) {
        if let Some(pending) = self.commands.scripts.login_streams.get_mut(session) {
            pending.scheduled = true;
            self.resume_interactive_login(session, cx);
        }
    }

    pub(in crate::features) fn resume_interactive_login(
        &mut self,
        session: &str,
        cx: &mut Context<Self>,
    ) {
        if !self
            .commands
            .scripts
            .login_streams
            .get(session)
            .is_some_and(|pending| pending.scheduled)
        {
            return;
        }
        let Some(metadata) = self.session.metadata(session) else {
            self.cancel_pending_login(session);
            return;
        };
        if metadata.disconnected
            || metadata.ssh_runtime_mode() == Some(SshRuntimeMode::Sftp)
            || self.security.screen_locked()
        {
            self.cancel_pending_login(session);
            return;
        }
        if matches!(metadata.launch_config, SessionLaunchConfig::Ssh(_))
            && metadata.confirmed_ssh_runtime_mode.is_none()
        {
            return;
        }
        let Some(config) = metadata.launch_config.interactive_post_login() else {
            self.cancel_pending_login(session);
            return;
        };
        let Some(instance) = self.session.input_instance(session).filter(|_| {
            self.script_target_available(session)
                && !self.commands.staged.has_owner(session)
                && !self.mcp.capabilities.terminal_executions.busy(session)
        }) else {
            self.cancel_pending_login(session);
            return;
        };
        let mut bindings = ScriptBindings::default();
        bindings.targets.insert(
            "target".into(),
            ScriptTarget::Existing {
                session_id: session.to_owned(),
                instance,
            },
        );
        let Some(source) = self.post_login_script_source(config, &mut bindings) else {
            self.cancel_pending_login(session);
            self.shell
                .set_operation(shell_status!("dialog.postLoginRulesInvalid", Attention));
            cx.notify();
            return;
        };
        let document = TerminalMacro::new_script(
            format!("post-login-{}", uuid()),
            rust_i18n::t!("dialog.postLoginModeInteractive").into_owned(),
            source,
        );
        let Ok(run) = self.run_terminal_script(&document, bindings, cx) else {
            self.cancel_pending_login(session);
            self.shell
                .set_operation(shell_status!("dialog.postLoginStartFailed", Attention));
            cx.notify();
            return;
        };
        // Reserve input before the asynchronous compile. Manual input can now
        // cancel this run even before its first attach request reaches the UI.
        let pending = self
            .commands
            .scripts
            .login_streams
            .remove(session)
            .expect("prepared login");
        self.terminal.cancel_pending_automatic_input(session);
        self.commands.scripts.owners.insert(
            session.to_owned(),
            ScriptLease {
                run,
                handle: SessionHandle {
                    id: session.to_owned(),
                    instance,
                },
                stream: pending.stream,
                login: Some(pending.output),
                created: false,
                delivery: None,
            },
        );
    }

    fn post_login_script_source(
        &self,
        config: &ConnectionPostLogin,
        bindings: &mut ScriptBindings,
    ) -> Option<String> {
        let plan = zzclawterm_automation_runtime::post_login::plan(config).ok()?;
        for (alias, send) in plan.secrets {
            let target = match send {
                PostLoginSend::Password {
                    credential_id,
                    account_id,
                } => {
                    let entry = self
                        .security
                        .credentials()
                        .iter()
                        .find(|c| c.id == *credential_id)?;
                    let candidate = entry
                        .prompt_candidates(self.security.passwords())
                        .into_iter()
                        .find(|candidate| {
                            candidate.account_id == *account_id
                                && candidate.enabled
                                && candidate.has_password
                        })?;
                    CredentialAutofillTarget::Vault(candidate)
                }
                PostLoginSend::Otp { otp_id } => {
                    let entry = self
                        .security
                        .otp_entries()
                        .iter()
                        .find(|entry| entry.id == *otp_id && entry.has_secret)?;
                    CredentialAutofillTarget::Otp(OtpPromptTarget {
                        id: entry.id.clone(),
                        issuer: entry.issuer.clone(),
                        username: entry.username.clone(),
                        prompt_regex: entry.prompt_regex.clone().unwrap_or_default(),
                    })
                }
                PostLoginSend::Literal(_) => return None,
            };
            bindings.secrets.insert(alias, target);
        }
        Some(plan.source)
    }
}
