//! Coordinate short operations across services, but never share their SSH authority.
//! Only clones of one SftpService have access to its idle channel.
use super::{OpenSftpSession, force_close_sftp_session};
use russh_sftp::client::Config;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use zzclawterm_core::models::ssh_runtime::SshRuntimeMode;
use zzclawterm_transport::SshSessionConfig;

#[cfg(test)]
mod tests;

const IDLE_LIFETIME: Duration = Duration::from_secs(10);
const SLOT_WAIT: Duration = Duration::from_secs(2);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

// This is only a contention key. In particular, two credentials for the same
// account may wait for each other, but can never receive each other's channel.
#[derive(PartialEq, Eq, Hash)]
struct Hop {
    host: String,
    port: u16,
    user: String,
    proxy: Option<(String, String, u16, Option<String>)>,
}

struct Endpoint {
    permit: Arc<Semaphore>,
    last_idle: Mutex<Weak<Lane>>,
}

impl Endpoint {
    fn new() -> Self {
        Self {
            permit: Arc::new(Semaphore::new(1)),
            last_idle: Mutex::default(),
        }
    }

    fn for_config(config: &SshSessionConfig) -> Arc<Self> {
        static ENDPOINTS: OnceLock<Mutex<HashMap<Vec<Hop>, Weak<Endpoint>>>> = OnceLock::new();
        let mut route = Vec::new();
        let mut next = Some(config);
        while let Some(hop) = next {
            // A command may contain credentials and can dial an arbitrary peer.
            if hop.host.is_empty() || hop.proxy.as_ref().is_some_and(|p| p.command.is_some()) {
                return Arc::new(Self::new());
            }
            route.push(Hop {
                host: hop.host.to_ascii_lowercase(),
                port: hop.port,
                user: hop.username.clone(),
                proxy: hop.proxy.as_ref().map(|p| {
                    (
                        p.protocol.clone(),
                        p.host.to_ascii_lowercase(),
                        p.port,
                        p.username.clone(),
                    )
                }),
            });
            next = hop.proxy_jump.as_deref();
        }
        let mut endpoints = ENDPOINTS
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        endpoints.retain(|_, endpoint| endpoint.strong_count() > 0);
        if let Some(endpoint) = endpoints.get(&route).and_then(Weak::upgrade) {
            return endpoint;
        }
        let endpoint = Arc::new(Self::new());
        endpoints.insert(route, Arc::downgrade(&endpoint));
        endpoint
    }
}

/// Wire limits are fixed on initialization. A channel opened for browsing
/// cannot silently change a transfer's packet size or concurrency budget.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Limits {
    packet: u32,
    reads: usize,
    writes: usize,
}

pub(super) struct Lane {
    endpoint: Arc<Endpoint>,
    idle: Mutex<Option<Idle>>,
    keep_alive: bool,
}

impl std::fmt::Debug for Lane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SftpLane")
    }
}

struct Idle {
    session: Option<OpenSftpSession>,
    limits: Limits,
    runtime: tokio::runtime::Handle,
    expiry: Option<tokio::task::AbortHandle>,
}

impl Drop for Idle {
    fn drop(&mut self) {
        if let Some(task) = self.expiry.take() {
            task.abort();
        }
        if let Some(session) = self.session.take() {
            self.runtime.spawn(discard(session));
        }
    }
}

pub(super) async fn discard(session: OpenSftpSession) {
    let _ = tokio::time::timeout(CLOSE_TIMEOUT, force_close_sftp_session(session)).await;
}

pub(super) struct Slot {
    lane: Arc<Lane>,
    limits: Limits,
    _permit: OwnedSemaphorePermit,
}

impl Lane {
    pub(super) fn new(config: &SshSessionConfig) -> Arc<Self> {
        Arc::new(Self {
            endpoint: Endpoint::for_config(config),
            idle: Mutex::default(),
            keep_alive: config.runtime_mode == SshRuntimeMode::Sftp,
        })
    }

    pub(super) fn shares_endpoint(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.endpoint, &other.endpoint)
    }

    fn take_idle(&self) -> Option<Idle> {
        self.idle.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    pub(super) async fn acquire(self: &Arc<Self>, config: &Config, parallel: bool) -> Option<Slot> {
        let permit = self.endpoint.permit.clone();
        let permit = if parallel {
            permit.try_acquire_owned().ok()?
        } else {
            tokio::time::timeout(SLOT_WAIT, permit.acquire_owned())
                .await
                .ok()?
                .ok()?
        };
        let previous = self
            .endpoint
            .last_idle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .upgrade();
        // Release an ordinary channel before a different SSH lease takes the
        // device's only slot. Closing a file-only session would disconnect it.
        if let Some(previous) = previous
            && !Arc::ptr_eq(&previous, self)
            && let Some(mut idle) = previous.take_idle()
            && let Some(session) = idle.session.take()
        {
            discard(session).await;
        }
        Some(Slot {
            lane: self.clone(),
            limits: Limits {
                packet: config.max_packet_len,
                reads: config.max_concurrent_reads,
                writes: config.max_concurrent_writes,
            },
            _permit: permit,
        })
    }
}

impl Slot {
    pub(super) async fn take_channel(&self) -> Option<OpenSftpSession> {
        let mut idle = self.lane.take_idle()?;
        let session = idle.session.take()?;
        if self.limits == idle.limits {
            return Some(session);
        }
        discard(session).await;
        None
    }
}

/// Return a channel to its service before releasing the endpoint permit.
/// Failed, private and already closed channels must not be parked.
pub(super) fn retain(mut session: OpenSftpSession) -> Option<OpenSftpSession> {
    let Some(slot) = session.slot.take() else {
        return Some(session);
    };
    if Arc::strong_count(&slot) != 1
        || session
            .connection
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_none()
    {
        return Some(session);
    }
    let lane = &slot.lane;
    let runtime = tokio::runtime::Handle::current();
    let expiry = if lane.keep_alive {
        None
    } else {
        *lane
            .endpoint
            .last_idle
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Arc::downgrade(lane);
        let weak = Arc::downgrade(lane);
        let task = runtime.spawn(async move {
            tokio::time::sleep(IDLE_LIFETIME).await;
            let Some(lane) = weak.upgrade() else { return };
            let mut idle = lane.idle.lock().unwrap_or_else(|e| e.into_inner());
            // A previous timer may have started running before its cancellation.
            if idle
                .as_ref()
                .and_then(|entry| entry.expiry.as_ref())
                .is_some_and(|task| task.id() == tokio::task::id())
            {
                idle.take();
            }
        });
        Some(task.abort_handle())
    };
    *lane.idle.lock().unwrap_or_else(|e| e.into_inner()) = Some(Idle {
        session: Some(session),
        limits: slot.limits,
        runtime,
        expiry,
    });
    None
}
