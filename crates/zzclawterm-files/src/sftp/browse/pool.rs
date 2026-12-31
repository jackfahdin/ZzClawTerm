use std::sync::Arc;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::sftp::session::SftpSessionFactory;
use crate::sftp::{OpenSftpSession, SftpTransferControl, endpoint_lane};

// Browsing has a local concurrency budget. The service's lane owns idle
// channels so a later metadata request can reuse the same subsystem.
pub(super) struct Pool {
    permits: Arc<Semaphore>,
}

impl Default for Pool {
    fn default() -> Self {
        Self {
            permits: Arc::new(Semaphore::new(2)),
        }
    }
}

pub(super) struct Lease {
    session: Option<OpenSftpSession>,
    _permit: OwnedSemaphorePermit,
}

impl Drop for Lease {
    fn drop(&mut self) {
        // A cancelled or failed listing can have outstanding requests.
        if let Some(session) = self.session.take()
            && !session.persistent
        {
            tokio::spawn(endpoint_lane::discard(session));
        }
    }
}

impl Lease {
    pub(super) fn session(&self) -> &OpenSftpSession {
        self.session.as_ref().expect("leased session")
    }

    pub(super) fn recycle(mut self) {
        if let Some(session) = self.session.take()
            && !session.persistent
        {
            self.session = endpoint_lane::retain(session);
        }
    }
}

impl Pool {
    pub(super) async fn acquire(
        &self,
        factory: &SftpSessionFactory,
        control: &SftpTransferControl,
    ) -> anyhow::Result<Lease> {
        let permit = control
            .until_cancelled(self.permits.clone().acquire_owned())
            .await??;
        let session = control.until_cancelled(factory.open()).await??;
        Ok(Lease {
            session: Some(session),
            _permit: permit,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Pool;
    use crate::sftp::session::SftpSessionFactory;
    use crate::sftp::{
        OpenSftpConnection, OpenSftpSession, SftpService, SftpTransferControl, close_sftp_session,
    };
    use russh_sftp::client::SftpSession;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test(start_paused = true)]
    async fn successful_browse_reuses_a_channel_and_idle_expiry_releases_it() {
        let (client, mut peer) = tokio::io::duplex(65536);
        let handshake = async {
            let size = peer.read_u32().await.unwrap();
            let mut init = vec![0; size as usize];
            peer.read_exact(&mut init).await.unwrap();
            assert_eq!(init[0], 1);
            peer.write_all(&[0, 0, 0, 5, 2, 0, 0, 0, 3]).await.unwrap();
        };
        let (session, ()) = tokio::join!(SftpSession::new(client), handshake);
        let sftp = Arc::new(session.unwrap());
        let pool = Arc::new(Pool::default());
        let service = SftpService::new(Default::default());
        let slot = service
            .lane
            .acquire(&Default::default(), false)
            .await
            .unwrap();
        let connection = Arc::new(Mutex::new(Some(OpenSftpConnection::Multiplex)));
        close_sftp_session(OpenSftpSession {
            sftp: sftp.clone(),
            connection: connection.clone(),
            persistent: false,
            slot: Some(Arc::new(slot)),
        })
        .await;
        let factory = service.session_factory();
        let lease = pool
            .acquire(&factory, &SftpTransferControl::new())
            .await
            .unwrap();
        assert!(Arc::ptr_eq(&lease.session().sftp, &sftp));
        lease.recycle();
        let reused = service.clone().session_factory().open().await.unwrap();
        assert!(Arc::ptr_eq(&reused.sftp, &sftp));
        close_sftp_session(reused).await;
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(11)).await;
        tokio::task::yield_now().await;
        assert!(connection.lock().unwrap().is_none());
        drop(peer);
    }

    #[tokio::test]
    async fn cancelled_waiter_does_not_open_an_extra_channel() {
        let pool = Arc::new(Pool::default());
        let _first = pool.permits.clone().acquire_owned().await.unwrap();
        let _second = pool.permits.clone().acquire_owned().await.unwrap();
        let control = SftpTransferControl::new();
        control.cancel();
        let factory = SftpSessionFactory::new(Default::default(), None, None, None);
        assert!(pool.acquire(&factory, &control).await.is_err());
        assert_eq!(pool.permits.available_permits(), 0);
    }
}
