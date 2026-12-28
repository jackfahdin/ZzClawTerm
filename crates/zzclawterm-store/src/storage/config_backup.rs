use std::fs::File;
use std::io::{self, Read, Write};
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
    ensure_not_same_existing_file(&database_path, &backup_path)?;
    ensure_parent_dir(&backup_path)?;
    write_atomic(&backup_path, |file| file.write_all(bytes)).map_err(|source| {
        StorageError::ConfigBackupCopy {
            from: database_path.clone(),
            to: backup_path.clone(),
            source,
        }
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
    // Canonical paths do not distinguish a second hard link to the database.
    // Fail closed on metadata errors other than a genuinely missing file.
    if left.try_exists().map_err(StorageError::ConfigBackupRead)?
        && right.try_exists().map_err(StorageError::ConfigBackupRead)?
        && same_file::is_same_file(left, right).map_err(StorageError::ConfigBackupRead)?
    {
        return Err(StorageError::ConfigBackupSamePath { path: left.into() });
    }
    Ok(())
}

pub(super) fn copy_config_database(from: &Path, to: &Path) -> Result<u64, StorageError> {
    validate_config_backup_source(from)?;
    ensure_not_same_existing_file(from, to)?;
    ensure_parent_dir(to)?;
    write_atomic(to, |file| io::copy(&mut File::open(from)?, file)).map_err(|source| {
        StorageError::ConfigBackupCopy {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
            source,
        }
    })
}

fn parent_dir(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn write_atomic<T>(path: &Path, write: impl FnOnce(&mut File) -> io::Result<T>) -> io::Result<T> {
    // Create exclusively with private permissions, and clean up on error or unwind.
    let mut staged = tempfile::Builder::new()
        .prefix(".zzclawterm-backup-")
        .make_in(parent_dir(path), crate::data_directory::private_new_file)?;
    let result = write(staged.as_file_mut())?;
    staged.as_file().sync_all()?;
    let temporary = staged.into_temp_path();
    crate::data_directory::replace_file(&temporary, path)?;
    sync_parent(path)?;
    Ok(result)
}

pub(super) fn sync_parent(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    match File::open(parent_dir(path))?.sync_all() {
        Ok(()) => {}
        // Some filesystems do not implement fsync for directory handles.
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::InvalidInput | io::ErrorKind::Unsupported
            ) => {}
        Err(e) => return Err(e),
    }
    // Windows uses MOVEFILE_WRITE_THROUGH in replace_file.
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{StorageError, copy_config_database, write_atomic, write_portable_snapshot_file};
    use std::fs;
    use std::io::{self, Write};

    #[test]
    fn backup_export_cannot_overwrite_database_through_an_alias() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("database.redb");
        fs::write(&db, b"original").unwrap();
        let alias = dir.path().join("other.zz");
        fs::hard_link(&db, &alias).unwrap();
        let reject = |path: &std::path::Path| {
            assert!(matches!(
                write_portable_snapshot_file(db.clone(), path, b"replacement"),
                Err(StorageError::ConfigBackupSamePath { .. })
            ));
            assert!(matches!(
                copy_config_database(&db, path),
                Err(StorageError::ConfigBackupSamePath { .. })
            ));
            assert_eq!(fs::read(&db).unwrap(), b"original");
        };
        reject(&db);
        reject(&alias);
        #[cfg(unix)]
        {
            let link = dir.path().join("link.zz");
            std::os::unix::fs::symlink(&db, &link).unwrap();
            reject(&link);
        }
    }

    #[test]
    fn failed_write_leaves_previous_backup_intact_and_removes_staging_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("saved.zz");
        fs::write(&path, b"valid").unwrap();
        let result = write_atomic(&path, |file| {
            file.write_all(b"partial")?;
            Err::<(), _>(io::Error::other("interrupted writer"))
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"valid");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        write_atomic(&path, |file| file.write_all(b"complete")).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"complete");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
        }
    }
}
