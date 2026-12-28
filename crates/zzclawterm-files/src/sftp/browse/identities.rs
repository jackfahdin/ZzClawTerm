use crate::sftp::{SftpIdentityKind, SftpRemoteIdentity, remote_metadata};
use crate::sftp::{SftpService, SftpTransferControl};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, mpsc};
use tokio_util::sync::CancellationToken;
use zzclawterm_transport::ssh_execution::streaming::{SshExecEvent, stream_ssh_command};

struct CachedName {
    name: Option<String>,
    expires: Instant,
}

struct CachedCatalog {
    entries: Arc<[SftpRemoteIdentity]>,
    expires: Instant,
}

#[derive(Default)]
pub(super) struct IdentityCache {
    catalogs: StdMutex<HashMap<SftpIdentityKind, CachedCatalog>>,
    owners: Mutex<HashMap<u32, CachedName>>,
    groups: Mutex<HashMap<u32, CachedName>>,
    /// 远端拒绝或不响应 exec 探测后，暂时停止重复查询，避免每次浏览都卡住。
    unavailable_until: std::sync::Mutex<Option<Instant>>,
}

/// 远端拒绝或无响应时，暂停所有者/组名称查询的时间。
const UNAVAILABLE_BACKOFF: Duration = Duration::from_secs(300);

const CATALOG_TTL: Duration = Duration::from_secs(300);

impl IdentityCache {
    pub(super) fn catalog(
        &self,
        service: &SftpService,
        kind: SftpIdentityKind,
    ) -> anyhow::Result<Arc<[SftpRemoteIdentity]>> {
        {
            let cache = self.catalogs.lock().unwrap_or_else(|err| err.into_inner());
            if let Some(entry) = cache
                .get(&kind)
                .filter(|entry| entry.expires > Instant::now())
            {
                return Ok(entry.entries.clone());
            }
        }

        // Do not hold a cache lock across the SSH round-trip. A failed manual
        // lookup must not suppress directory enrichment or prevent a retry.
        let entries = remote_metadata::list_remote_identities(
            &service.config,
            service.multiplex.clone(),
            kind,
        )?;
        self.catalogs
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .insert(
                kind,
                CachedCatalog {
                    entries: entries.clone(),
                    expires: Instant::now() + CATALOG_TTL,
                },
            );
        Ok(entries)
    }

    fn enrichment_available(&self) -> bool {
        let mut blocked = self
            .unavailable_until
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        match *blocked {
            Some(until) if until > Instant::now() => false,
            Some(_) => {
                *blocked = None;
                true
            }
            None => true,
        }
    }

    fn suppress_enrichment(&self) {
        let mut blocked = self
            .unavailable_until
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *blocked = Some(Instant::now() + UNAVAILABLE_BACKOFF);
    }

    pub(super) async fn resolve_listing(
        &self,
        service: &SftpService,
        uids: HashSet<u32>,
        gids: HashSet<u32>,
        control: &SftpTransferControl,
        budget: Duration,
    ) -> (HashMap<u32, String>, HashMap<u32, String>) {
        match tokio::time::timeout(budget, async {
            tokio::join!(
                self.resolve(service, "passwd", uids, control),
                self.resolve(service, "group", gids, control),
            )
        })
        .await
        {
            Ok(names) => names,
            Err(_) => {
                // 丢弃 join 中的 future 会跳过 resolve 的失败处理，仍需记录退避状态。
                if !control.is_cancelled() {
                    self.suppress_enrichment();
                }
                Default::default()
            }
        }
    }

    async fn resolve(
        &self,
        service: &SftpService,
        database: &'static str,
        ids: HashSet<u32>,
        control: &SftpTransferControl,
    ) -> HashMap<u32, String> {
        if ids.is_empty() {
            return HashMap::new();
        }
        let cache = if database == "passwd" {
            &self.owners
        } else {
            &self.groups
        };
        let Ok(mut cache) = control.until_cancelled(cache.lock()).await else {
            return HashMap::new();
        };
        let now = Instant::now();
        cache.retain(|_, entry| entry.expires > now);
        let mut result = HashMap::new();
        let mut missing = Vec::new();
        for id in ids {
            match cache.get(&id) {
                Some(entry) => {
                    if let Some(name) = &entry.name {
                        result.insert(id, name.clone());
                    }
                }
                None => missing.push(id),
            }
        }
        missing.sort_unstable();
        for batch in missing.chunks(128) {
            if control.is_cancelled() || !self.enrichment_available() {
                break;
            }
            let names = query(service, database, batch, control).await;
            if control.is_cancelled() {
                break;
            }
            let Some(names) = names else {
                // 探测被拒绝或没有响应，后续目录直接使用数字 UID/GID。
                self.suppress_enrichment();
                return result;
            };
            let now = Instant::now();
            for id in batch {
                let name = names.get(id).cloned();
                if let Some(name) = &name {
                    result.insert(*id, name.clone());
                }
                if cache.len() >= 4096 {
                    // Expiry order bounds both positive and negative entries.
                    if let Some(oldest) = cache
                        .iter()
                        .min_by_key(|(_, e)| e.expires)
                        .map(|(id, _)| *id)
                    {
                        cache.remove(&oldest);
                    }
                }
                let ttl = if name.is_some() { 300 } else { 30 };
                cache.insert(
                    *id,
                    CachedName {
                        name,
                        expires: now + Duration::from_secs(ttl),
                    },
                );
            }
        }
        result
    }
}

async fn query(
    service: &SftpService,
    database: &str,
    ids: &[u32],
    control: &SftpTransferControl,
) -> Option<HashMap<u32, String>> {
    let keys = ids.iter().map(u32::to_string).collect::<Vec<_>>().join(" ");
    let (tx, mut rx) = mpsc::channel(32);
    let cancel = CancellationToken::new();
    let _cancel_on_drop = cancel.clone().drop_guard();
    let task = tokio::spawn(stream_ssh_command(
        service.config.clone(),
        service.multiplex.clone(),
        format!("getent {database} {keys}").into_bytes(),
        Duration::from_secs(10),
        cancel,
        tx,
    ));
    let mut output = Vec::new();
    let mut status = None;
    let mut valid = true;
    while let Ok(Some(event)) = control.until_cancelled(rx.recv()).await {
        match event {
            SshExecEvent::Output {
                data,
                stderr: false,
            } if output.len() + data.len() <= 1024 * 1024 => output.extend(data),
            SshExecEvent::Output { stderr: false, .. }
            | SshExecEvent::OutputDropped { .. }
            | SshExecEvent::TimedOut
            | SshExecEvent::Failed { .. } => {
                valid = false;
                break;
            }
            SshExecEvent::ExitStatus(code) => status = Some(code),
            _ => {}
        }
    }
    // Closing delivery stops the exec helper and closes its channel, including on cancellation.
    drop(rx);
    let _ = tokio::time::timeout(Duration::from_secs(3), task).await;
    if !valid || !matches!(status, Some(0 | 2)) || control.is_cancelled() {
        return None;
    }
    Some(
        String::from_utf8_lossy(&output)
            .lines()
            .filter_map(|line| {
                let mut fields = line.split(':');
                let name = fields.next()?;
                fields.next()?;
                let id = fields.next()?.parse::<u32>().ok()?;
                ids.contains(&id).then(|| (id, name.to_string()))
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use crate::sftp::{SftpIdentityKind, SftpService, SftpTransferControl};
    use russh::keys::ssh_key::private::{Ed25519Keypair, KeypairData};
    use russh::server::{Auth, ChannelOpenHandle, Msg, Session};
    use russh::{Channel, ChannelId};
    use std::collections::HashSet;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use std::time::{Duration, Instant};
    use zzclawterm_transport::{
        SshHostKey, SshHostKeyDecision, SshHostKeyVerifier, SshSessionConfig,
        open_ssh_multiplex_handle,
    };

    struct AcceptKey;
    impl SshHostKeyVerifier for AcceptKey {
        fn verify(&self, _: &SshHostKey) -> Result<SshHostKeyDecision, String> {
            Ok(SshHostKeyDecision::Accept)
        }
    }
    struct Peer {
        commands: Arc<AtomicUsize>,
        channels: std::collections::HashMap<ChannelId, Channel<Msg>>,
    }
    impl russh::server::Handler for Peer {
        type Error = russh::Error;
        async fn auth_none(&mut self, _: &str) -> Result<Auth, Self::Error> {
            Ok(Auth::Accept)
        }
        async fn channel_open_session(
            &mut self,
            channel: Channel<Msg>,
            reply: ChannelOpenHandle,
            _: &mut Session,
        ) -> Result<(), Self::Error> {
            self.channels.insert(channel.id(), channel);
            reply.accept().await;
            Ok(())
        }
        async fn exec_request(
            &mut self,
            id: ChannelId,
            command: &[u8],
            session: &mut Session,
        ) -> Result<(), Self::Error> {
            self.commands.fetch_add(1, Ordering::SeqCst);
            session.channel_success(id)?;
            if command.starts_with(b"getent passwd |") || command.starts_with(b"getent group |") {
                let record = if command.starts_with(b"getent passwd |") {
                    "owner:1000"
                } else {
                    "staff:1000"
                };
                session.data(id, record.as_bytes().to_vec())?;
                session.eof(id)?;
                session.exit_status_request(id, 0)?;
                session.close(id)?;
                return Ok(());
            }
            let found = command == b"getent passwd 1000";
            if found {
                session.data(id, b"owner:x:1000:100:Test:/home/test:/bin/sh\n".to_vec())?;
            }
            session.eof(id)?;
            session.exit_status_request(id, if found { 0 } else { 2 })?;
            session.close(id)?;
            Ok(())
        }
    }

    #[tokio::test]
    async fn identities_cache_positive_negative_and_expired_queries_without_cross_service_reuse() {
        tokio::time::timeout(Duration::from_secs(15), async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let commands = Arc::new(AtomicUsize::new(0));
            let peer_commands = commands.clone();
            let server = tokio::spawn(async move {
                let (socket, _) = listener.accept().await.unwrap();
                let config = Arc::new(russh::server::Config {
                    keys: vec![
                        russh::keys::PrivateKey::new(
                            KeypairData::Ed25519(Ed25519Keypair::from_seed(&[24; 32])),
                            "browse-test",
                        )
                        .unwrap(),
                    ],
                    auth_rejection_time: Duration::ZERO,
                    ..Default::default()
                });
                let _ = russh::server::run_stream(
                    config,
                    socket,
                    Peer {
                        commands: peer_commands,
                        channels: Default::default(),
                    },
                )
                .await
                .unwrap()
                .await;
            });
            let service = tokio::task::spawn_blocking(move || {
                let config = SshSessionConfig {
                    host: "127.0.0.1".into(),
                    port,
                    username: "test".into(),
                    allow_none_auth: true,
                    host_key_verifier: Some(Arc::new(AcceptKey)),
                    ..Default::default()
                };
                let multiplex = open_ssh_multiplex_handle(config.clone()).unwrap();
                SftpService::with_multiplex(config, multiplex).unwrap()
            })
            .await
            .unwrap();
            let control = SftpTransferControl::new();
            let cache = &service.browse.identities;
            for _ in 0..2 {
                let names = cache
                    .resolve(&service, "passwd", HashSet::from([1000]), &control)
                    .await;
                assert_eq!(names.get(&1000).map(String::as_str), Some("owner"));
            }
            assert_eq!(commands.load(Ordering::SeqCst), 1);
            for _ in 0..2 {
                assert!(
                    cache
                        .resolve(&service, "passwd", HashSet::from([9999]), &control)
                        .await
                        .is_empty()
                );
            }
            assert_eq!(commands.load(Ordering::SeqCst), 2);
            cache.owners.lock().await.get_mut(&1000).unwrap().expires =
                Instant::now() - Duration::from_secs(1);
            assert!(
                cache
                    .resolve(&service, "passwd", HashSet::from([1000]), &control)
                    .await
                    .contains_key(&1000)
            );
            assert_eq!(commands.load(Ordering::SeqCst), 3);
            let isolated = SftpService::with_multiplex(
                service.config.clone(),
                service.multiplex.clone().unwrap(),
            )
            .unwrap();
            assert!(
                isolated
                    .browse
                    .identities
                    .resolve(&isolated, "passwd", HashSet::from([1000]), &control)
                    .await
                    .contains_key(&1000)
            );
            assert_eq!(commands.load(Ordering::SeqCst), 4);
            control.cancel();
            assert!(
                cache
                    .resolve(&service, "passwd", HashSet::from([1001]), &control)
                    .await
                    .is_empty()
            );
            assert_eq!(commands.load(Ordering::SeqCst), 4);
            tokio::task::spawn_blocking(move || {
                let owners = service.identity_catalog(SftpIdentityKind::Owner).unwrap();
                let groups = service.identity_catalog(SftpIdentityKind::Group).unwrap();
                assert_eq!(owners[0].name, "owner");
                assert_eq!(groups[0].name, "staff");
                assert!(Arc::ptr_eq(
                    &owners,
                    &service
                        .clone()
                        .identity_catalog(SftpIdentityKind::Owner)
                        .unwrap()
                ));
                assert_eq!(commands.load(Ordering::SeqCst), 6);
                service
                    .browse
                    .identities
                    .catalogs
                    .lock()
                    .unwrap()
                    .get_mut(&SftpIdentityKind::Owner)
                    .unwrap()
                    .expires = Instant::now();
                service.identity_catalog(SftpIdentityKind::Owner).unwrap();
                isolated.identity_catalog(SftpIdentityKind::Owner).unwrap();
                assert_eq!(commands.load(Ordering::SeqCst), 8);
            })
            .await
            .unwrap();
            server.abort();
        })
        .await
        .unwrap();
    }

    struct RefusingPeer {
        silent: bool,
        commands: Arc<AtomicUsize>,
        channels: std::collections::HashMap<ChannelId, Channel<Msg>>,
    }

    impl russh::server::Handler for RefusingPeer {
        type Error = russh::Error;

        async fn auth_none(&mut self, _: &str) -> Result<Auth, Self::Error> {
            Ok(Auth::Accept)
        }

        async fn channel_open_session(
            &mut self,
            channel: Channel<Msg>,
            reply: ChannelOpenHandle,
            _: &mut Session,
        ) -> Result<(), Self::Error> {
            self.channels.insert(channel.id(), channel);
            reply.accept().await;
            Ok(())
        }

        async fn exec_request(
            &mut self,
            id: ChannelId,
            _: &[u8],
            session: &mut Session,
        ) -> Result<(), Self::Error> {
            self.commands.fetch_add(1, Ordering::SeqCst);
            // 不支持命令通道的服务器会直接拒绝 exec 探测。
            if !self.silent {
                session.channel_failure(id)?;
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn refused_exec_suppresses_later_identity_lookups() {
        check_refused_exec_backoff(false).await;
    }

    #[tokio::test]
    async fn silent_exec_suppresses_later_identity_lookups() {
        check_refused_exec_backoff(true).await;
    }

    async fn check_refused_exec_backoff(silent: bool) {
        tokio::time::timeout(Duration::from_secs(15), async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let commands = Arc::new(AtomicUsize::new(0));
            let peer_commands = commands.clone();
            let server = tokio::spawn(async move {
                let (socket, _) = listener.accept().await.unwrap();
                let config = Arc::new(russh::server::Config {
                    keys: vec![
                        russh::keys::PrivateKey::new(
                            KeypairData::Ed25519(Ed25519Keypair::from_seed(&[25; 32])),
                            "browse-refuse-test",
                        )
                        .unwrap(),
                    ],
                    auth_rejection_time: Duration::ZERO,
                    ..Default::default()
                });
                let _ = russh::server::run_stream(
                    config,
                    socket,
                    RefusingPeer {
                        silent,
                        commands: peer_commands,
                        channels: Default::default(),
                    },
                )
                .await
                .unwrap()
                .await;
            });
            let service = tokio::task::spawn_blocking(move || {
                let config = SshSessionConfig {
                    host: "127.0.0.1".into(),
                    port,
                    username: "test".into(),
                    allow_none_auth: true,
                    host_key_verifier: Some(Arc::new(AcceptKey)),
                    ..Default::default()
                };
                let multiplex = open_ssh_multiplex_handle(config.clone()).unwrap();
                SftpService::with_multiplex(config, multiplex).unwrap()
            })
            .await
            .unwrap();
            let control = SftpTransferControl::new();
            let cache = &service.browse.identities;
            for _ in 0..3 {
                assert!(
                    cache
                        .resolve(&service, "passwd", HashSet::from([1000]), &control)
                        .await
                        .is_empty()
                );
            }
            // 拒绝结果被记住，后续目录浏览不会重复打开 exec 通道。
            assert_eq!(commands.load(Ordering::SeqCst), 1);
            server.abort();
            tokio::task::spawn_blocking(move || drop(service))
                .await
                .unwrap();
        })
        .await
        .unwrap();
    }
}
