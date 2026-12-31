//! A shell can exhaust the server's session-channel limit on one SSH connection.
use super::RemoteFileService;
use crate::sftp::SftpService;
use zzclawterm_core::models::ssh_runtime::SshRuntimeMode;
use zzclawterm_transport::SshSessionConfig;
use zzclawterm_transport::connection_attempt::ShellAvailability;

#[cfg(test)]
mod ssh_tests;

impl RemoteFileService {
    pub(super) fn active_sftp(&self) -> &SftpService {
        self.companion
            .get()
            .and_then(Option::as_ref)
            .unwrap_or(&self.sftp_service)
    }

    pub(super) fn probe_sftp(&self) -> anyhow::Result<()> {
        let Err(refused) = self.sftp()?.list_dir(".") else {
            return Ok(());
        };
        let Some(primary) = &self.multiplex else {
            return Err(refused);
        };
        if !channel_refused(&refused)
            || self.companion.get().is_some()
            || self.sftp_service.sudo_lease().is_some()
            || primary.is_closed()
            || primary.shell_availability() == ShellAvailability::Unavailable
        {
            return Err(refused);
        }
        let Some(config) = companion_config(&self.config) else {
            return Err(refused);
        };
        // This runs under the backend selection lock. Never publish a service
        // before its probe succeeds, including to concurrent export requests.
        let companion = SftpService::new(config);
        let result = companion.list_dir(".").map(|_| ());
        let _ = self.companion.set(result.is_ok().then_some(companion));
        result
    }
}

fn channel_refused(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<russh::Error>(),
        Some(russh::Error::ChannelOpenFailure(
            russh::ChannelOpenFailure::AdministrativelyProhibited
        ))
    )
}

fn companion_config(config: &SshSessionConfig) -> Option<SshSessionConfig> {
    if config.runtime_mode != SshRuntimeMode::Standard || !config.remote_file_browser_enabled() {
        return None;
    }
    let mut companion = config.clone();
    let mut hop = &mut companion;
    loop {
        // The transport can automatically answer a keyboard-interactive prompt
        // with a configured password even without a prompt provider. Require a
        // software key on every hop and remove interactive capabilities.
        if hop.attempt.is_cancelled()
            || hop.agent_auth
            || hop.auto_fill_otp
            || hop.otp_id.is_some()
            || hop.allow_none_auth
            || hop
                .key_auth
                .as_ref()
                .is_none_or(|key| key.key_data.is_empty())
            || hop.host_key_verifier.is_none()
            || hop
                .proxy
                .as_ref()
                .is_some_and(|proxy| proxy.command.is_some())
        {
            return None;
        }
        hop.password = None;
        hop.security_keys = None;
        hop.credential_provider = None;
        hop.otp_provider = None;
        hop.agent_prompt_provider = None;
        hop.agent_stored_key_provider = None;
        hop.agent_forwarding = false;
        hop.agent_forwarding_config = None;
        let Some(jump) = hop.proxy_jump.as_deref_mut() else {
            break;
        };
        hop = jump;
    }
    companion.runtime_mode = SshRuntimeMode::Sftp;
    companion.apply_runtime_policy().ok()?;
    Some(companion)
}

#[cfg(test)]
mod tests {
    use super::{channel_refused, companion_config};
    use std::sync::Arc;
    use zzclawterm_core::models::ssh_runtime::SshRuntimeMode;
    use zzclawterm_transport::{
        SshCredentialPrompt, SshCredentialProvider, SshHostKey, SshHostKeyDecision,
        SshHostKeyVerifier, SshKeyAuthConfig, SshSessionConfig,
    };

    struct NoPrompts;
    impl SshHostKeyVerifier for NoPrompts {
        fn verify(&self, _: &SshHostKey) -> Result<SshHostKeyDecision, String> {
            unreachable!()
        }
    }
    impl SshCredentialProvider for NoPrompts {
        fn request_secret(&self, _: &SshCredentialPrompt) -> Result<Option<String>, String> {
            unreachable!()
        }
    }

    fn configured() -> SshSessionConfig {
        SshSessionConfig {
            key_auth: Some(SshKeyAuthConfig {
                key_data: "test fixture".into(),
                cert_data: None,
                passphrase: None,
            }),
            credential_provider: Some(Arc::new(NoPrompts)),
            host_key_verifier: Some(Arc::new(NoPrompts)),
            host_key_alias: Some("trusted".into()),
            ..Default::default()
        }
    }

    #[test]
    fn only_a_typed_channel_refusal_can_trigger_another_connection() {
        let refusal =
            russh::Error::ChannelOpenFailure(russh::ChannelOpenFailure::AdministrativelyProhibited);
        assert!(channel_refused(
            &anyhow::Error::new(refusal).context("probe")
        ));
        assert!(!channel_refused(&anyhow::anyhow!(
            "AdministrativelyProhibited"
        )));
        assert!(!channel_refused(
            &russh::Error::ChannelOpenFailure(russh::ChannelOpenFailure::ResourceShortage).into()
        ));
    }

    #[test]
    fn companion_preserves_trust_and_strips_prompt_providers_on_every_hop() {
        let mut primary = configured();
        primary.proxy_jump = Some(Box::new(configured()));
        let companion = companion_config(&primary).unwrap();
        assert_eq!(companion.runtime_mode, SshRuntimeMode::Sftp);
        assert_eq!(primary.runtime_mode, SshRuntimeMode::Standard);
        for (original, prepared) in [
            (&primary, &companion),
            (
                primary.proxy_jump.as_deref().unwrap(),
                companion.proxy_jump.as_deref().unwrap(),
            ),
        ] {
            assert_eq!(original.host_key_alias, prepared.host_key_alias);
            assert!(Arc::ptr_eq(
                original.host_key_verifier.as_ref().unwrap(),
                prepared.host_key_verifier.as_ref().unwrap()
            ));
            assert!(original.credential_provider.is_some());
            assert!(prepared.credential_provider.is_none());
        }
    }

    #[test]
    fn interactive_or_untrusted_hops_and_file_only_sessions_never_redial() {
        let mut config = configured();
        config.runtime_mode = SshRuntimeMode::Sftp;
        assert!(companion_config(&config).is_none());
        for change in [
            (|cfg: &mut SshSessionConfig| cfg.auto_fill_otp = true) as fn(&mut SshSessionConfig),
            |cfg| cfg.otp_id = Some("fixture".into()),
            |cfg| cfg.agent_auth = true,
            |cfg| cfg.host_key_verifier = None,
            |cfg| cfg.key_auth = None,
            |cfg| cfg.attempt.cancel(),
        ] {
            let mut hop = configured();
            change(&mut hop);
            assert!(companion_config(&hop).is_none());
            let mut primary = configured();
            primary.proxy_jump = Some(Box::new(hop));
            assert!(companion_config(&primary).is_none());
        }
    }
}
