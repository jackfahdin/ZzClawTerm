use crate::sftp::filename_tests::{service, service_with_rename};
use crate::sftp::{SftpTransferControl, is_sftp_transfer_cancelled};
use crate::sftp_transfer_types::{SftpPathTransferOptions, SftpTransferOptions};

#[test]
fn resume_replays_the_failed_window_on_the_same_handle_and_obeys_the_retry_limit()
-> anyhow::Result<()> {
    for fail_publish in [false, true] {
        let (service, files) = service_with_rename(
            "UTF-8",
            Default::default(),
            Some([65536, 32768, 8192, 32]),
            false,
        );
        let options = SftpTransferOptions::default()
            .with_buffer_size_bytes(8192)
            .with_resume_broken_transfer(true)
            .with_max_retries(1);
        let window = crate::sftp::sftp_upload_buffer_size(&options);
        {
            let mut peer = files.lock().unwrap();
            peer.contents
                .insert(b"/file".to_vec(), b"original".to_vec());
            // The second window can have successful writes after this failure.
            peer.fail_write_once_at = Some(window as u64 + 8192);
            peer.fail_publish = fail_publish;
        }
        let directory = tempfile::tempdir()?;
        let source = directory.path().join("source");
        let payload = vec![0xab; 3 * window + 7];
        std::fs::write(&source, &payload)?;
        let result = service.upload_file_with_progress_and_control_options(
            source,
            "/file",
            SftpTransferControl::new(),
            options,
            |_| {},
        );
        let peer = files.lock().unwrap();
        assert_eq!(peer.open_flags.len(), 1);
        assert_eq!(peer.open_handles, 0);
        assert_eq!(peer.contents.len(), 1);
        assert!(peer.fail_write_once_at.is_none());
        assert!(peer.writes.iter().all(|size| *size <= 8192));
        if fail_publish {
            assert!(result.is_err());
            assert_eq!(peer.contents[b"/file".as_slice()], b"original");
        } else {
            assert_eq!(result?.bytes, payload.len() as u64);
            assert_eq!(peer.contents[b"/file".as_slice()], payload);
        }
    }
    Ok(())
}

#[test]
fn publish_prefers_posix_rename_and_rolls_back_a_failed_v3_publish() -> anyhow::Result<()> {
    for posix in [true, false] {
        for fail in [true, false] {
            let (service, files) = service_with_rename("UTF-8", Default::default(), None, posix);
            {
                let mut peer = files.lock().unwrap();
                peer.contents
                    .insert(b"/file".to_vec(), b"original".to_vec());
                peer.fail_publish = fail;
            }
            let directory = tempfile::tempdir()?;
            let source = directory.path().join("source");
            std::fs::write(&source, b"uploaded")?;
            let result = service.upload_file(&source, "/file");
            assert_eq!(result.is_err(), fail);
            let peer = files.lock().unwrap();
            assert_eq!(peer.contents.len(), 1);
            assert_eq!(
                peer.contents[b"/file".as_slice()],
                if fail { b"original" } else { b"uploaded" }
            );
            assert_eq!(peer.request_kinds.contains(&18), !posix);
            assert_eq!(peer.request_kinds.contains(&200), posix);
            assert_eq!(peer.open_handles, 0);
        }
    }
    Ok(())
}

#[test]
fn failed_backup_cleanup_reports_the_preserved_original_and_never_replays_publish()
-> anyhow::Result<()> {
    let (service, files) = service("UTF-8");
    {
        let mut peer = files.lock().unwrap();
        peer.contents
            .insert(b"/file".to_vec(), b"original".to_vec());
        peer.remove_error = Some(3);
    }
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("source");
    std::fs::write(&source, b"new")?;
    let summary = service.upload_file_with_progress_and_control_options(
        source,
        "/file",
        SftpTransferControl::new(),
        SftpTransferOptions::default().with_max_retries(2),
        |_| {},
    )?;
    let peer = files.lock().unwrap();
    assert_eq!(summary.retained_backups.len(), 1);
    assert_eq!(
        peer.contents[summary.retained_backups[0].as_bytes()],
        b"original"
    );
    assert_eq!(peer.contents[b"/file".as_slice()], b"new");
    assert_eq!(peer.open_flags.len(), 1);
    Ok(())
}

#[test]
fn failed_v3_publish_never_restores_over_a_competing_writer() -> anyhow::Result<()> {
    let (service, files) = service("UTF-8");
    {
        let mut peer = files.lock().unwrap();
        peer.contents
            .insert(b"/file".to_vec(), b"original".to_vec());
        peer.occupy_on_publish = true;
    }
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("source");
    std::fs::write(&source, b"new")?;
    let options = SftpPathTransferOptions::default()
        .with_transfer_options(SftpTransferOptions::default().with_max_retries(2));
    let retry = options.with_transfer_options(options.transfer_options().clone());
    let result = service.upload_path_with_progress_and_path_options(
        source,
        "/file",
        SftpTransferControl::new(),
        options,
        |_| {},
    );
    assert!(result.is_err());
    assert!(retry.upload_restart_required());
    let peer = files.lock().unwrap();
    assert_eq!(peer.open_flags.len(), 1);
    assert_eq!(peer.contents[b"/file".as_slice()], b"concurrent");
    assert_eq!(peer.contents.len(), 2);
    assert!(peer.contents.iter().any(
        |(path, contents)| path.starts_with(b"/.zzclawterm-backup-") && contents == b"original"
    ));
    Ok(())
}

#[test]
fn cancellation_or_a_target_change_before_publish_only_removes_the_owned_stage()
-> anyhow::Result<()> {
    for cancel in [false, true] {
        let (service, files) = service("UTF-8");
        files
            .lock()
            .unwrap()
            .contents
            .insert(b"/file".to_vec(), b"original".to_vec());
        let directory = tempfile::tempdir()?;
        let source = directory.path().join("source");
        std::fs::write(&source, vec![3; 256 * 1024])?;
        let control = SftpTransferControl::new();
        let signal = control.clone();
        let observed = files.clone();
        let result = service.upload_file_with_progress_and_control_options(
            source,
            "/file",
            control,
            SftpTransferOptions::default().with_max_retries(2),
            move |progress| {
                let mut peer = observed.lock().unwrap();
                if progress.bytes_transferred == 0 {
                    assert_eq!(peer.contents[b"/file".as_slice()], b"original");
                } else if cancel {
                    signal.cancel();
                } else {
                    peer.contents.insert(b"/file".to_vec(), b"changed".to_vec());
                }
            },
        );
        assert_eq!(is_sftp_transfer_cancelled(&result.unwrap_err()), cancel);
        let peer = files.lock().unwrap();
        assert_eq!(
            peer.contents[b"/file".as_slice()],
            if cancel {
                b"original".as_slice()
            } else {
                b"changed"
            }
        );
        assert_eq!(peer.contents.len(), 1);
        assert_eq!(peer.open_flags.len(), 1);
        assert_eq!(peer.open_handles, 0);
        assert!(!peer.request_kinds.contains(&18));
    }
    Ok(())
}
