use crate::remote_file::RemoteFileService;
use russh::keys::ssh_key::private::{Ed25519Keypair, KeypairData};
use russh::server::{Auth, ChannelOpenHandle, Msg, Session};
use russh::{Channel, ChannelId, ChannelOpenFailure};
use russh_sftp::protocol::{Handle, Name, SftpHandle, SftpString, Status, StatusCode};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use zzclawterm_transport::{
    SshHostKey, SshHostKeyDecision, SshHostKeyVerifier, SshKeyAuthConfig, SshSessionConfig,
    open_ssh_multiplex_handle,
};

#[derive(Default)]
struct Observations {
    verified: AtomicUsize,
    subsystems: AtomicUsize,
}

impl SshHostKeyVerifier for Observations {
    fn verify(&self, _: &SshHostKey) -> Result<SshHostKeyDecision, String> {
        self.verified.fetch_add(1, Ordering::SeqCst);
        Ok(SshHostKeyDecision::Accept)
    }
}

struct Device {
    available: bool,
    channel: Option<Channel<Msg>>,
    observed: Arc<Observations>,
}

impl russh::server::Handler for Device {
    type Error = russh::Error;

    async fn auth_publickey_offered(
        &mut self,
        _: &str,
        _: russh::server::PublicKeyOffer<'_>,
    ) -> Result<Auth, Self::Error> {
        Ok(Auth::Accept)
    }

    async fn auth_publickey(
        &mut self,
        _: &str,
        _: russh::server::VerifiedPublicKey<'_>,
    ) -> Result<Auth, Self::Error> {
        Ok(Auth::Accept)
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        if std::mem::take(&mut self.available) {
            self.channel = Some(channel);
            reply.accept().await;
        } else {
            reply
                .reject(ChannelOpenFailure::AdministrativelyProhibited)
                .await;
        }
        Ok(())
    }

    async fn subsystem_request(
        &mut self,
        id: ChannelId,
        name: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        assert_eq!(name, "sftp");
        self.observed.subsystems.fetch_add(1, Ordering::SeqCst);
        session.channel_success(id)?;
        let stream = self.channel.take().unwrap().into_stream();
        tokio::spawn(russh_sftp::server::run(stream, EmptyDirectory));
        Ok(())
    }
}

struct EmptyDirectory;

impl russh_sftp::server::Handler for EmptyDirectory {
    type Error = StatusCode;

    fn unimplemented(&self) -> Self::Error {
        StatusCode::OpUnsupported
    }

    async fn opendir(&mut self, id: u32, _: SftpString) -> Result<Handle, Self::Error> {
        Ok(Handle {
            id,
            handle: "dir".into(),
        })
    }

    async fn readdir(&mut self, _: u32, _: SftpHandle) -> Result<Name, Self::Error> {
        Err(StatusCode::Eof)
    }

    async fn close(&mut self, id: u32, _: SftpHandle) -> Result<Status, Self::Error> {
        Ok(Status {
            id,
            status_code: StatusCode::Ok,
            error_message: String::new(),
            language_tag: String::new(),
        })
    }
}

fn test_key(seed: u8) -> russh::keys::PrivateKey {
    russh::keys::PrivateKey::new(
        KeypairData::Ed25519(Ed25519Keypair::from_seed(&[seed; 32])),
        "sftp-test",
    )
    .unwrap()
}

async fn check_refusal(allow_companion: bool) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let observed = Arc::new(Observations::default());
    let peer_observed = observed.clone();
    let server = tokio::spawn(async move {
        let mut config = russh::server::Config::default();
        config.keys = vec![test_key(23)];
        config.auth_rejection_time = Duration::ZERO;
        let config = Arc::new(config);
        // Leave the listener open so an unexpected redial is counted, rather
        // than silently turning it into a connection-refused error.
        let mut availability = [false, allow_companion].into_iter();
        loop {
            let (socket, _) = listener.accept().await.unwrap();
            let peer = Device {
                available: availability.next().unwrap_or(false),
                channel: None,
                observed: peer_observed.clone(),
            };
            let config = config.clone();
            tokio::spawn(async move {
                let session = russh::server::run_stream(config, socket, peer)
                    .await
                    .unwrap();
                let _ = session.await;
            });
        }
    });
    let config = SshSessionConfig {
        host: "127.0.0.1".into(),
        port,
        key_auth: Some(SshKeyAuthConfig {
            key_data: test_key(31)
                .to_openssh(russh::keys::ssh_key::LineEnding::LF)
                .unwrap()
                .to_string()
                .into(),
            cert_data: None,
            passphrase: None,
        }),
        host_key_verifier: Some(observed.clone()),
        ..Default::default()
    };
    tokio::time::timeout(
        Duration::from_secs(15),
        tokio::task::spawn_blocking(move || {
            let primary = open_ssh_multiplex_handle(config.clone()).unwrap();
            let service = RemoteFileService::with_multiplex(config, primary.clone()).unwrap();
            let clone = service.clone();
            if allow_companion {
                assert!(service.list_dir(".").unwrap().is_empty());
                assert!(clone.list_dir(".").unwrap().is_empty());
            } else {
                assert!(service.probe_sftp().is_err());
                assert!(clone.probe_sftp().is_err());
            }
            primary.disconnect().unwrap();
            assert!(clone.list_dir(".").is_err());
        }),
    )
    .await
    .unwrap()
    .unwrap();
    server.abort();
    assert_eq!(observed.verified.load(Ordering::SeqCst), 2);
    assert_eq!(
        observed.subsystems.load(Ordering::SeqCst),
        usize::from(allow_companion)
    );
}

#[tokio::test]
async fn refused_primary_reuses_one_verified_companion_until_disconnect() {
    check_refusal(true).await;
}

#[tokio::test]
async fn refused_companion_is_not_redialed_by_the_next_probe() {
    check_refusal(false).await;
}
