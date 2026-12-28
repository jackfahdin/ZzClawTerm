use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use super::StorageError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigBackupInfo {
    pub database_path: PathBuf,
    pub backup_path: PathBuf,
    pub bytes: u64,
    pub safety_backup_path: Option<PathBuf>,
}

pub(super) fn ensure_parent_dir(path: &Path) -> Result<(), StorageError> {
    let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    else {
        return Ok(());
    };
    std::fs::create_dir_all(parent).map_err(|source| StorageError::CreateDir {
        path: parent.to_path_buf(),
        source,
    })
}

pub(super) fn write_portable_snapshot_file(
    database_path: PathBuf,
    output_path: impl AsRef<Path>,
    bytes: &[u8],
) -> Result<ConfigBackupInfo, StorageError> {
    let backup_path = output_path.as_ref().to_path_buf();
    ensure_parent_dir(&backup_path)?;
    std::fs::write(&backup_path, bytes).map_err(|source| StorageError::ConfigBackupCopy {
        from: database_path.clone(),
        to: backup_path.clone(),
        source,
    })?;

    Ok(ConfigBackupInfo {
        database_path,
        backup_path,
        bytes: bytes.len().try_into().unwrap_or(u64::MAX),
        safety_backup_path: None,
    })
}

pub(super) fn validate_config_backup_source(path: &Path) -> Result<(), StorageError> {
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => {}
        Ok(_) => return Err(StorageError::ConfigBackupNotFile { path: path.into() }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(StorageError::ConfigBackupMissing { path: path.into() });
        }
        Err(error) => return Err(StorageError::ConfigBackupRead(error)),
    }
    Ok(())
}

// Legacy snapshots can contain a 64 MiB database plus the encrypted envelope.
// Native database copies use streaming I/O and are not snapshot payloads.
const MAX_SNAPSHOT_BYTES: usize = 65 * 1024 * 1024;

pub(super) fn read_snapshot(
    path: &Path,
    cancelled: impl Fn() -> bool,
) -> Result<Vec<u8>, StorageError> {
    validate_config_backup_source(path)?;
    let file = File::open(path).map_err(StorageError::ConfigBackupRead)?;
    read_snapshot_file(file, path, cancelled)
}

pub(crate) fn read_snapshot_file(
    mut file: File,
    path: &Path,
    cancelled: impl Fn() -> bool,
) -> Result<Vec<u8>, StorageError> {
    let metadata = file.metadata().map_err(StorageError::ConfigBackupRead)?;
    if !metadata.is_file() {
        return Err(StorageError::ConfigBackupNotFile { path: path.into() });
    }
    let too_large = || StorageError::InvalidData("configuration backup exceeds 65 MiB".into());
    if metadata.len() > MAX_SNAPSHOT_BYTES as u64 {
        return Err(too_large());
    }
    let mut data = Vec::with_capacity(metadata.len() as usize);
    let mut chunk = [0u8; 64 * 1024];
    loop {
        if cancelled() {
            return Err(StorageError::ConfigBackupRead(
                io::ErrorKind::Interrupted.into(),
            ));
        }
        let count = file
            .read(&mut chunk)
            .map_err(StorageError::ConfigBackupRead)?;
        if count == 0 {
            return Ok(data);
        }
        // A file can grow between the metadata check and the last read.
        if count > MAX_SNAPSHOT_BYTES - data.len() {
            return Err(too_large());
        }
        data.extend_from_slice(&chunk[..count]);
    }
}

pub(super) fn ensure_not_same_existing_file(left: &Path, right: &Path) -> Result<(), StorageError> {
    if !left.exists() || !right.exists() {
        return Ok(());
    }
    let left = left.canonicalize().ok();
    let right = right.canonicalize().ok();
    if let (Some(left), Some(right)) = (left, right)
        && left == right
    {
        return Err(StorageError::ConfigBackupSamePath { path: left });
    }
    Ok(())
}

pub(super) fn copy_config_database(from: &Path, to: &Path) -> Result<u64, StorageError> {
    validate_config_backup_source(from)?;
    ensure_parent_dir(to)?;
    std::fs::copy(from, to).map_err(|source| StorageError::ConfigBackupCopy {
        from: from.to_path_buf(),
        to: to.to_path_buf(),
        source,
    })
}
