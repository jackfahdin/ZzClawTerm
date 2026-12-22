use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use gpui::Entity;
use zzclawterm_core::SshKey;
use zzclawterm_transport::ssh_keys::SshPrivateKeyFormat;
use zzclawterm_ui::{ZzClawDialogHandle, ZzClawInputState};

pub(in crate::features) struct KeySummary {
    pub name: String,
    pub public: String,
    pub fingerprint: String,
}

pub(in crate::features) struct KeyTools {
    pub dialog: ZzClawDialogHandle,
    pub active: Arc<AtomicBool>,
    pub password: Entity<ZzClawInputState>,
    pub format: SshPrivateKeyFormat,
    pub busy: bool,
    pub error: Option<String>,
    pub exported: bool,
    // Encrypted catalog snapshot. Never re-target an open export after a sync.
    pub target: SshKey,
    pub retry: Option<(bool, std::path::PathBuf)>,
}

impl KeyTools {
    pub(in crate::features) fn file_name(&self, public: bool) -> String {
        let ext = if public {
            ".pub"
        } else if self.format == SshPrivateKeyFormat::Pkcs8Pem {
            ".pem"
        } else {
            ""
        };
        format!("id_ssh{ext}")
    }
}

impl Drop for KeyTools {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
    }
}
