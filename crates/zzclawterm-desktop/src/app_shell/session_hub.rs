use std::sync::Arc;
use zzclawterm_transport::SessionManager;

pub(crate) mod ssh_connections;
use self::ssh_connections::SshConnectionPool;

/// Process-level owner for transport runtimes shared by every workspace window.
///
/// Presentation, focus and prompt state remain window-local. The manager is
/// shared so moving a tab only changes ownership and never tears down its PTY,
/// SSH, Telnet or serial transport.
#[derive(Clone)]
pub struct SessionHub {
    manager: Arc<SessionManager>,
    security_keys: Arc<zzclawterm_transport::security_key::SecurityKeyService>,
    ssh_connections: SshConnectionPool,
    android_devices: zzclawterm_android::devices::SharedDeviceService,
}

impl SessionHub {
    pub fn new() -> Self {
        Self {
            manager: Arc::new(SessionManager::with_ssh_services(
                zzclawterm_transport::ssh_services::SshSessionServices {
                    file_session_probe: Some(Arc::new(
                        zzclawterm_files::session_probe::SftpSessionProbe,
                    )),
                },
            )),
            security_keys: Default::default(),
            ssh_connections: SshConnectionPool::default(),
            android_devices: Default::default(),
        }
    }

    pub(crate) fn ssh_connections(&self) -> SshConnectionPool {
        self.ssh_connections.clone()
    }

    pub(crate) fn security_keys(
        &self,
    ) -> Arc<zzclawterm_transport::security_key::SecurityKeyService> {
        self.security_keys.clone()
    }

    pub fn manager(&self) -> Arc<SessionManager> {
        Arc::clone(&self.manager)
    }
    pub(crate) fn android_devices(&self) -> zzclawterm_android::devices::SharedDeviceService {
        self.android_devices.clone()
    }
}

impl Default for SessionHub {
    fn default() -> Self {
        Self::new()
    }
}
