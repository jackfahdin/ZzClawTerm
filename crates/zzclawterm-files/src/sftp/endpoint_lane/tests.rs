use super::{IDLE_LIFETIME, Lane, SLOT_WAIT, Slot, retain};
use crate::sftp::{OpenSftpConnection, OpenSftpSession, SftpService};
use russh_sftp::client::{Config, SftpSession};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
use zzclawterm_core::models::ssh_runtime::SshRuntimeMode;
use zzclawterm_transport::{SshProxyConfig, SshSessionConfig};

async fn session(slot: Slot) -> (OpenSftpSession, DuplexStream) {
    let (client, mut peer) = tokio::io::duplex(256);
    let handshake = async {
        let size = peer.read_u32().await.unwrap();
        let mut init = vec![0; size as usize];
        peer.read_exact(&mut init).await.unwrap();
        assert_eq!(init[0], 1);
        peer.write_all(&[0, 0, 0, 5, 2, 0, 0, 0, 3]).await.unwrap();
    };
    let (sftp, ()) = tokio::join!(SftpSession::new(client), handshake);
    (
        OpenSftpSession {
            sftp: Arc::new(sftp.unwrap()),
            connection: Arc::new(Mutex::new(Some(OpenSftpConnection::Multiplex))),
            persistent: false,
            slot: Some(Arc::new(slot)),
        },
        peer,
    )
}

#[tokio::test(start_paused = true)]
async fn queued_request_receives_the_channel_before_its_wait_timeout() {
    let lane = Lane::new(&Default::default());
    let limits = Config::default();
    let first = lane.acquire(&limits, false).await.unwrap();
    let (channel, _peer) = session(first).await;
    let original = channel.sftp.clone();
    let mut next = std::pin::pin!(lane.acquire(&limits, false));
    assert!(futures::poll!(&mut next).is_pending());
    assert!(retain(channel).is_none());
    let slot = next.await.unwrap();
    let reused = slot.take_channel().await.unwrap();
    assert!(Arc::ptr_eq(&original, &reused.sftp));
}

#[tokio::test(start_paused = true)]
async fn parallel_work_bypasses_contention_and_an_ordinary_wait_has_a_bound() {
    let lane = Lane::new(&Default::default());
    let limits = Config::default();
    let first = lane.acquire(&limits, false).await.unwrap();
    let start = tokio::time::Instant::now();
    assert!(lane.acquire(&limits, true).await.is_none());
    assert_eq!(start.elapsed(), Duration::ZERO);
    assert!(lane.acquire(&limits, false).await.is_none());
    assert!(start.elapsed() >= SLOT_WAIT);
    drop(first);
    assert!(lane.acquire(&limits, true).await.is_some());
}

#[tokio::test(start_paused = true)]
async fn different_services_coordinate_but_never_borrow_each_others_authentication() {
    let mut config = SshSessionConfig {
        host: "same-device.invalid".into(),
        ..Default::default()
    };
    let first = SftpService::new(config.clone());
    let identical = SftpService::new(config.clone());
    config.host_key_alias = Some("other-host-key".into());
    config.password = Some("test fixture".into());
    let other = SftpService::new(config);
    let limits = Config::default();
    for candidate in [&identical, &other] {
        assert!(first.lane.shares_endpoint(&candidate.lane));
        let (channel, _peer) = session(first.lane.acquire(&limits, false).await.unwrap()).await;
        let connection = channel.connection.clone();
        assert!(retain(channel).is_none());
        let next = candidate.lane.acquire(&limits, false).await.unwrap();
        assert!(next.take_channel().await.is_none());
        assert!(connection.lock().unwrap().is_none());
    }
}

#[tokio::test(start_paused = true)]
async fn file_only_channel_survives_idle_and_closes_with_its_last_service_clone() {
    let service = SftpService::new(SshSessionConfig {
        runtime_mode: SshRuntimeMode::Sftp,
        ..Default::default()
    });
    let clone = service.clone();
    let slot = service
        .lane
        .acquire(&Config::default(), false)
        .await
        .unwrap();
    let (channel, _peer) = session(slot).await;
    let connection = channel.connection.clone();
    assert!(retain(channel).is_none());
    drop(service);
    tokio::time::advance(IDLE_LIFETIME * 3).await;
    assert!(connection.lock().unwrap().is_some());
    drop(clone);
    tokio::task::yield_now().await;
    assert!(connection.lock().unwrap().is_none());
}

#[tokio::test(start_paused = true)]
async fn mismatched_transfer_limits_close_the_previous_channel() {
    let lane = Lane::new(&Default::default());
    let mut config = Config::default();
    let (channel, _peer) = session(lane.acquire(&config, false).await.unwrap()).await;
    let connection = channel.connection.clone();
    assert!(retain(channel).is_none());
    config.max_concurrent_reads += 1;
    let next = lane.acquire(&config, false).await.unwrap();
    assert!(next.take_channel().await.is_none());
    assert!(connection.lock().unwrap().is_none());
}

#[test]
fn proxy_jumps_and_explicit_proxies_have_independent_limits() {
    let mut config = SshSessionConfig {
        host: "via-jump.invalid".into(),
        ..Default::default()
    };
    let direct = Lane::new(&config);
    config.proxy_jump = Some(Box::new(SshSessionConfig {
        host: "jump.invalid".into(),
        ..Default::default()
    }));
    let jump = Lane::new(&config);
    assert!(!jump.shares_endpoint(&direct));
    config.proxy_jump = None;
    config.proxy = Some(SshProxyConfig {
        host: "proxy.invalid".into(),
        port: 1080,
        protocol: "socks5".into(),
        username: None,
        command: None,
        password: None,
    });
    let proxy = Lane::new(&config);
    assert!(!proxy.shares_endpoint(&direct));
    assert!(!proxy.shares_endpoint(&jump));
}
