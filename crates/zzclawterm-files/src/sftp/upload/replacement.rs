//! An upload attempt owns a sibling only after an exclusive OPEN succeeds.
//! Never infer ownership, or an acknowledged byte count, from a pathname.

#[cfg(test)]
mod tests;

use super::preserved_times;
use crate::sftp::upload_metadata::restore_staged_metadata;
use crate::sftp::upload_runtime::{
    RemoteSnapshot, UploadRetryUnsafe, UploadRuntime, confirmed_failure, require_absent_file,
};
use crate::sftp::upload_source::UploadReader;
use crate::sftp::{
    SftpTransferControl, await_sftp_request, is_sftp_transfer_cancelled, posix_rename_unsupported,
    sftp_upload_buffer_size,
};
use crate::sftp_transfer_types::{SftpTransferOptions, SftpTransferProgress};
use russh_sftp::client::{SftpSession, fs::File};
use russh_sftp::protocol::{FileAttributes, OpenFlags};
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

#[derive(Debug, thiserror::Error)]
#[error("The upload rename could not be verified")]
struct PublicationUncertain;

fn sibling(path: &[u8], kind: &str) -> Vec<u8> {
    // Stay below NAME_MAX even if the destination itself is at the limit.
    let start = path
        .iter()
        .rposition(|b| *b == b'/')
        .map_or(0, |idx| idx + 1);
    let mut sibling = path[..start].to_vec();
    sibling.extend_from_slice(
        format!(".zzclawterm-{kind}-{}", uuid::Uuid::new_v4().simple()).as_bytes(),
    );
    // Windows OpenSSH derives execute bits from the file extension.
    if let Some(dot) = path[start..].iter().rposition(|b| *b == b'.') {
        let extension = &path[start + dot + 1..];
        if (1..=16).contains(&extension.len()) && extension.iter().all(u8::is_ascii_alphanumeric) {
            sibling.push(b'.');
            sibling.extend_from_slice(extension);
        }
    }
    sibling
}

#[expect(clippy::too_many_arguments)]
pub(super) async fn upload<F: FnMut(SftpTransferProgress) + Send>(
    session: &SftpSession,
    target: &[u8],
    local_path: &Path,
    remote_path: &str,
    control: &SftpTransferControl,
    options: &SftpTransferOptions,
    runtime: &UploadRuntime,
    reader: &mut UploadReader,
    progress: &mut F,
    original: RemoteSnapshot,
) -> anyhow::Result<u64> {
    let staged = sibling(target, "upload");
    // The sibling may initially belong to a different group. Leave group
    // access, special bits and shared writes for the final metadata restore.
    // Windows OpenSSH needs its owner/other ACL supplied at OPEN.
    let mode = original.attributes().permissions.expect("verified mode") & 0o705;
    let mut file = match await_sftp_request(
        control,
        session.open_with_flags_and_attributes_bytes(
            staged.clone(),
            OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE,
            FileAttributes {
                permissions: Some(mode),
                ..FileAttributes::empty()
            },
        ),
    )
    .await
    {
        Ok(file) => file,
        Err(error) => {
            if confirmed_failure(&error) {
                runtime.rejected_open(target, Some(&original));
            }
            return Err(error);
        }
    };

    let total = reader.metadata.as_ref().map(std::fs::Metadata::len);
    let mut checkpoint = None;
    let mut opened = None;
    let mut pending_end = 0;
    let mut restoring = false;
    let mut bytes = 0;
    let mut report = |bytes| {
        progress(SftpTransferProgress {
            phase: None,
            remote_path: remote_path.to_owned(),
            local_path: local_path.to_owned(),
            bytes_transferred: bytes,
            total_bytes: total,
            item_count_completed: None,
            item_count_total: None,
        })
    };
    let result = async {
        let initial = RemoteSnapshot::staged_file(session, &staged, &file, control).await?;
        anyhow::ensure!(initial.attributes().size == Some(0), UploadRetryUnsafe);
        let opened = opened.insert(initial);
        anyhow::ensure!(
            opened
                .attributes()
                .permissions
                .is_some_and(|value| value & 0o7777 & !mode == 0),
            "Staged upload has unsafe creation permissions"
        );
        report(0);
        let mut buffer = vec![0; sftp_upload_buffer_size(options)];
        loop {
            control.wait_if_paused().await?;
            let read = reader.file.read(&mut buffer).await?;
            if read == 0 {
                break;
            }
            anyhow::ensure!(
                total.is_none_or(|size| bytes + read as u64 <= size),
                "Upload source grew while reading"
            );
            pending_end = bytes + read as u64;
            write_chunk(
                &mut file,
                &buffer[..read],
                bytes,
                control,
                options.resume_broken_transfer.then_some(runtime),
            )
            .await?;
            bytes += read as u64;
            report(bytes);
        }
        anyhow::ensure!(
            total == Some(bytes),
            "Upload source size could not be verified"
        );
        let written = RemoteSnapshot::staged_file(session, &staged, &file, control).await?;
        anyhow::ensure!(
            written.attributes().size == Some(bytes)
                && written.attributes().uid == opened.attributes().uid
                && written.attributes().gid == opened.attributes().gid
                && written.attributes().permissions == opened.attributes().permissions
                && written.handle_mode() == opened.handle_mode(),
            UploadRetryUnsafe
        );
        if let Some(times) = preserved_times(options, reader.metadata.as_ref())
            && let Err(error) = await_sftp_request(control, file.set_metadata(times)).await
            && !confirmed_failure(&error)
        {
            return Err(error);
        }
        restoring = true;
        restore_staged_metadata(&file, original.attributes(), &written, control).await?;
        let ready = RemoteSnapshot::staged_file(session, &staged, &file, control).await?;
        let attrs = ready.attributes();
        let expected = original.attributes();
        anyhow::ensure!(
            attrs.size == Some(bytes)
                && attrs.permissions == expected.permissions
                && expected.uid.is_none_or(|uid| attrs.uid == Some(uid))
                && expected.gid.is_none_or(|gid| attrs.gid == Some(gid))
                && ready.consistent_modes(opened),
            "Staged upload attributes could not be verified"
        );
        let ready = checkpoint.insert(ready);
        await_sftp_request(control, file.shutdown()).await?;
        publish(session, target, &original, &staged, ready, control, runtime).await
    }
    .await;

    match result {
        Ok(()) => {
            runtime.finish_file(target, checkpoint.expect("published upload"));
            Ok(bytes)
        }
        Err(error) if error.is::<PublicationUncertain>() => {
            // The stage may already be gone. A file now at its old name could
            // belong to another writer, even if its attributes happen to match.
            runtime.block();
            Err(error)
        }
        Err(error) => {
            // A cancellation must still close and clean up the owned sibling.
            // Never guess after a lost rename response or a changed pathname.
            let cleanup = async {
                let cleanup_control = SftpTransferControl::new();
                let candidate;
                let expected = if let Some(ready) = &checkpoint {
                    ready
                } else {
                    let opened = opened.as_ref().ok_or(UploadRetryUnsafe)?;
                    settle_pending(&mut file, &cleanup_control).await?;
                    let current =
                        RemoteSnapshot::staged_file(session, &staged, &file, &cleanup_control)
                            .await?;
                    let attrs = current.attributes();
                    let matches =
                        |known: &FileAttributes| attrs.uid == known.uid && attrs.gid == known.gid;
                    anyhow::ensure!(
                        attrs
                            .size
                            .is_some_and(|size| (bytes..=pending_end).contains(&size))
                            && (matches(opened.attributes())
                                || (restoring && matches(original.attributes())))
                            && (attrs.permissions == opened.attributes().permissions
                                || (restoring
                                    && attrs.permissions == original.attributes().permissions))
                            && current.consistent_modes(opened),
                        UploadRetryUnsafe
                    );
                    candidate = current;
                    &candidate
                };
                file.shutdown().await?;
                expected
                    .verify_path(session, &staged, &cleanup_control)
                    .await?;
                session.remove_file_bytes(staged).await?;
                Ok::<_, anyhow::Error>(())
            };
            let cleaned = matches!(
                tokio::time::timeout(Duration::from_secs(2), cleanup).await,
                Ok(Ok(()))
            );
            if !cleaned || error.is::<UploadRetryUnsafe>() || control.is_cancelled() {
                runtime.block();
            } else {
                runtime.finish_file(target, original);
            }
            if !cleaned && !is_sftp_transfer_cancelled(&error) {
                return Err(error.context("Could not verify cleanup of the staged upload"));
            }
            Err(error)
        }
    }
}

/// Keep the local bytes until the entire window is acknowledged. A failed
/// WRITE may have later packets already on the server, leaving a hole. Rewind
/// the verified handle to this window's start, never to a path-reported size.
async fn write_chunk(
    file: &mut File,
    chunk: &[u8],
    offset: u64,
    control: &SftpTransferControl,
    resume: Option<&UploadRuntime>,
) -> anyhow::Result<()> {
    loop {
        let result = async {
            await_sftp_request(control, file.write_all(chunk)).await?;
            await_sftp_request(control, file.drain_writes()).await
        }
        .await;
        let Err(error) = result else {
            return Ok(());
        };
        if is_sftp_transfer_cancelled(&error) {
            return Err(error);
        }
        if !confirmed_failure(&error) {
            return Err(error.context(UploadRetryUnsafe));
        }
        if !resume.is_some_and(UploadRuntime::take_retry) {
            return Err(error);
        }
        settle_pending(file, control).await?;
        file.seek(std::io::SeekFrom::Start(offset)).await?;
    }
}

async fn settle_pending(file: &mut File, control: &SftpTransferControl) -> anyhow::Result<()> {
    // One rejection consumes one outstanding ACK in the bounded write window.
    for _ in 0..=64 {
        match await_sftp_request(control, file.drain_writes()).await {
            Ok(()) => return Ok(()),
            Err(error) if confirmed_failure(&error) => continue,
            Err(error) if is_sftp_transfer_cancelled(&error) => return Err(error),
            Err(error) => return Err(error.context(UploadRetryUnsafe)),
        }
    }
    Err(UploadRetryUnsafe.into())
}

async fn publish(
    session: &SftpSession,
    target: &[u8],
    original: &RemoteSnapshot,
    staged: &[u8],
    ready: &RemoteSnapshot,
    control: &SftpTransferControl,
    runtime: &UploadRuntime,
) -> anyhow::Result<()> {
    ready.verify_path(session, staged, control).await?;
    original.verify_path(session, target, control).await?;
    control.check_cancelled()?;
    // Once a rename starts, wait for its definite outcome even on cancellation.
    // An unacknowledged publish cannot be repeated or rolled back blindly.
    let finalize = SftpTransferControl::new();
    match session
        .posix_rename_bytes(staged.to_vec(), target.to_vec())
        .await
    {
        Ok(()) => {
            return ready
                .verify_path(session, target, &finalize)
                .await
                .map_err(|error| error.context(PublicationUncertain));
        }
        Err(error) if posix_rename_unsupported(&error) => {}
        Err(error) => return Err(rename_error(error)),
    }
    let backup = sibling(target, "backup");
    require_absent_file(session, &backup, control).await?;
    original.verify_path(session, target, control).await?;
    ready.verify_path(session, staged, control).await?;
    control.check_cancelled()?;
    let backup_warning = || {
        format!(
            "Upload interrupted; original may remain in {}",
            String::from_utf8_lossy(&backup)
        )
    };
    if let Err(error) = session.rename_bytes(target, &backup[..]).await {
        let error = rename_error(error);
        return Err(if error.is::<PublicationUncertain>() {
            error.context(backup_warning())
        } else {
            error
        });
    }

    // Plain v3 RENAME must refuse an occupied destination. Do not remove a
    // competing file to make room, including while recovering the original.
    let publish = async {
        original.verify_path(session, &backup, &finalize).await?;
        ready.verify_path(session, staged, &finalize).await?;
        control.check_cancelled()?;
        session
            .rename_bytes(staged, target)
            .await
            .map_err(rename_error)
    }
    .await;
    if let Err(error) = publish {
        if error.is::<PublicationUncertain>()
            || require_absent_file(session, target, &finalize)
                .await
                .is_err()
            || original
                .verify_path(session, &backup, &finalize)
                .await
                .is_err()
            || session.rename_bytes(&backup[..], target).await.is_err()
        {
            runtime.block();
            return Err(error.context(backup_warning()));
        }
        return Err(error);
    }
    if let Err(error) = ready.verify_path(session, target, &finalize).await {
        runtime.block();
        return Err(error.context(PublicationUncertain).context(format!(
            "Could not verify replacement; original retained in {}",
            String::from_utf8_lossy(&backup)
        )));
    }
    if original
        .verify_path(session, &backup, &finalize)
        .await
        .is_err()
        || session.remove_file_bytes(backup.clone()).await.is_err()
    {
        runtime.retain_backup(backup);
    }
    Ok(())
}

fn rename_error(error: russh_sftp::client::error::Error) -> anyhow::Error {
    let error = anyhow::Error::new(error);
    if confirmed_failure(&error) {
        error
    } else {
        error.context(PublicationUncertain)
    }
}
