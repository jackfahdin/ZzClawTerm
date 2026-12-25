//! Every SFTP data channel is opened from the operation's immutable access context.
use super::sudo::{SERVER_COMMAND, SftpSudoError, SftpSudoLease};
use super::{OpenSftpConnection, OpenSftpSession, SFTP_COMPATIBILITY_CACHE, open_sftp_channel};
use russh_sftp::client::{Config, SftpSession};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zzclawterm_transport::ssh_channel::SshChannelConnection;
use zzclawterm_transport::ssh_execution::sudo::{SudoError, open_sudo_exec};
use zzclawterm_transport::{SshMultiplexHandle, SshSessionConfig};

/// Reuse one authenticated SSH connection for dedicated SFTP channels.
#[derive(Clone, Default)]
pub(super) struct DedicatedConnectionCache {
    owner: Arc<Mutex<Option<Arc<SshChannelConnection>>>>,
}

impl DedicatedConnectionCache {
    fn cached(&self) -> Option<Arc<SshChannelConnection>> {
        self.owner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .map(Arc::clone)
    }

    fn store(&self, owner: &Arc<SshChannelConnection>) {
        *self
            .owner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::clone(owner));
    }

    fn discard(&self, stale: &Arc<SshChannelConnection>) {
        let mut cached = self
            .owner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if cached
            .as_ref()
            .is_some_and(|owner| Arc::ptr_eq(owner, stale))
        {
            *cached = None;
        }
    }
}

impl std::fmt::Debug for DedicatedConnectionCache {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("DedicatedConnectionCache")
    }
}

#[derive(Clone)]
pub(super) struct SftpSessionFactory {
    pub(super) config: SshSessionConfig,
    pub(super) multiplex: Option<SshMultiplexHandle>,
    pub(super) sudo: Option<SftpSudoLease>,
    pub(super) dedicated: Option<DedicatedConnectionCache>,
}

impl SftpSessionFactory {
    pub(super) fn new(
        config: SshSessionConfig,
        multiplex: Option<SshMultiplexHandle>,
        sudo: Option<SftpSudoLease>,
        dedicated: Option<DedicatedConnectionCache>,
    ) -> Self {
        Self {
            config,
            multiplex,
            sudo,
            dedicated,
        }
    }

    async fn dedicated_owner(&self) -> anyhow::Result<Option<Arc<SshChannelConnection>>> {
        let Some(cache) = &self.dedicated else {
            return Ok(None);
        };
        if let Some(owner) = cache.cached() {
            return Ok(Some(owner));
        }
        let owner = Arc::new(SshChannelConnection::connect(&self.config, None).await?);
        cache.store(&owner);
        Ok(Some(owner))
    }

    fn discard_dedicated_owner(&self, stale: &Arc<SshChannelConnection>) {
        if let Some(cache) = &self.dedicated {
            cache.discard(stale);
        }
    }

    pub(super) async fn open(&self) -> anyhow::Result<OpenSftpSession> {
        let mut config = Config::default();
        if let Some(depth) = self.config.sftp.pipeline_depth {
            config.max_concurrent_reads = depth.clamp(4, 64) as usize;
            config.max_concurrent_writes = depth.clamp(4, 64) as usize;
        }
        self.open_with_config(config).await
    }

    pub(super) async fn open_with_config(
        &self,
        mut config: Config,
    ) -> anyhow::Result<OpenSftpSession> {
        if let Some(lease) = &self.sudo {
            lease.check()?;
        }
        let cache = SFTP_COMPATIBILITY_CACHE
            .try_with(Clone::clone)
            .ok()
            .flatten();
        if let Some(session) = cache
            .as_ref()
            .and_then(|cache| cache.lock().unwrap_or_else(|e| e.into_inner()).clone())
        {
            return Ok(session);
        }
        config.max_write_packet_len = config.max_packet_len;
        if self.config.sftp.compatibility_mode {
            config.max_concurrent_reads = 1;
            config.max_concurrent_writes = 1;
        }
        let (sftp, connection) = if let Some(lease) = &self.sudo {
            let multiplex = self.multiplex.as_ref().ok_or(SudoError::ExecUnavailable)?;
            anyhow::ensure!(
                multiplex.same_connection(lease.connection()),
                SudoError::ExecUnavailable
            );
            let channel = match open_sudo_exec(
                &self.config,
                multiplex,
                SERVER_COMMAND,
                lease.password()?,
                lease.cancellation(),
            )
            .await
            {
                Ok(channel) => channel,
                Err(error) => {
                    lease.invalidate();
                    return Err(error.into());
                }
            };
            lease.register_channel(channel.completion())?;
            let status = channel.status();
            let cancellation = lease.cancellation();
            let result = tokio::select! {
                biased;
                _ = cancellation.cancelled() => return Err(SudoError::Cancelled.into()),
                result = tokio::time::timeout(Duration::from_secs(30), SftpSession::new_with_config(channel, config)) => result,
            };
            let sftp = match result {
                Ok(Ok(sftp)) => sftp,
                failure => {
                    lease.invalidate();
                    let error = *status.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(error) = error {
                        return Err(error.into());
                    }
                    return match failure {
                        Err(_) => Err(SftpSudoError::InitializationTimeout.into()),
                        Ok(Err(_)) => Err(SftpSudoError::ProtocolInitialization.into()),
                        Ok(Ok(_)) => unreachable!(),
                    };
                }
            };
            (sftp, OpenSftpConnection::Multiplex)
        } else {
            // Reuse a cached authenticated connection when available. If the
            // cached peer refuses a channel, discard it and retry once with a
            // fresh connection before returning the failure.
            let mut attempt = 0;
            loop {
                attempt += 1;
                let shared = self.dedicated_owner().await?;
                let owner = match &shared {
                    Some(owner) => Arc::clone(owner),
                    None => Arc::new(
                        SshChannelConnection::connect(&self.config, self.multiplex.as_ref())
                            .await?,
                    ),
                };
                let channel =
                    match open_sftp_channel(&owner, self.config.sftp.compatibility_mode).await {
                        Ok(channel) => channel,
                        Err(error) => {
                            let Some(cached) = &shared else {
                                return Err(error);
                            };
                            self.discard_dedicated_owner(cached);
                            if attempt >= 2 {
                                return Err(error);
                            }
                            continue;
                        }
                    };
                if channel.request_subsystem(true, "sftp").await.is_err() {
                    drop(channel.into_stream());
                    if let Some(cached) = &shared {
                        self.discard_dedicated_owner(cached);
                    } else {
                        let _ = owner.close("SFTP startup failed").await;
                    }
                    if attempt >= 2 {
                        anyhow::bail!("failed to start SFTP subsystem");
                    }
                    continue;
                }
                let result = tokio::time::timeout(
                    Duration::from_secs(30),
                    SftpSession::new_with_config(channel.into_stream(), config.clone()),
                )
                .await;
                let sftp = match result {
                    Ok(Ok(sftp)) => sftp,
                    failure => {
                        if let Some(cached) = &shared {
                            self.discard_dedicated_owner(cached);
                        } else {
                            let _ = owner.close("SFTP initialization failed").await;
                        }
                        return match failure {
                            Err(_) => Err(anyhow::anyhow!("SFTP initialization timed out")),
                            Ok(Err(error)) => Err(error.into()),
                            Ok(Ok(_)) => unreachable!(),
                        };
                    }
                };
                let connection = match (&shared, self.multiplex.is_some()) {
                    (Some(owner), _) => OpenSftpConnection::Shared(Arc::clone(owner)),
                    (None, true) => OpenSftpConnection::Multiplex,
                    (None, false) => OpenSftpConnection::Dedicated(owner),
                };
                break (sftp, connection);
            }
        };
        let session = OpenSftpSession {
            sftp: Arc::new(sftp),
            connection: Arc::new(Mutex::new(Some(connection))),
            persistent: cache.is_some(),
        };
        if let Some(lease) = &self.sudo {
            lease.register(&session.sftp)?;
        }
        if let Some(cache) = cache {
            *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some(session.clone());
        }
        Ok(session)
    }
}
