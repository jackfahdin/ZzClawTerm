//! SFTP path tokens, metadata formatting, and remote identity lookup.
use super::{RemoteFilePath, SftpFileType, SftpPathCodec, SshMultiplexHandle, SshSessionConfig};
use super::{SftpIdentityKind, SftpRemoteIdentity};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;
use zzclawterm_transport::ssh_execution::SshExecService;

const CATALOG_MAX_BYTES: usize = 1024 * 1024;
const CATALOG_MAX_ENTRIES: usize = 4096;
const CATALOG_TIMEOUT: Duration = Duration::from_secs(3);
const IDENTITY_LOOKUP_TIMEOUT: Duration = Duration::from_secs(10);

pub(super) fn attrs_to_sftp_file_type(
    attrs: &russh_sftp::protocol::FileAttributes,
) -> SftpFileType {
    match attrs.file_type() {
        russh_sftp::protocol::FileType::File => SftpFileType::File,
        russh_sftp::protocol::FileType::Dir => SftpFileType::Directory,
        russh_sftp::protocol::FileType::Symlink => SftpFileType::Symlink,
        russh_sftp::protocol::FileType::Other => SftpFileType::Other,
    }
}

pub(super) fn remote_file_name(path: &str) -> String {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .to_string()
}

pub(super) fn remote_file_path_bytes(
    codec: &SftpPathCodec,
    path: &RemoteFilePath,
) -> anyhow::Result<Vec<u8>> {
    path.raw_path()?
        .map(Ok)
        .unwrap_or_else(|| codec.encode_path(&path.display_path))
}

pub(super) fn rename_target_path_bytes(
    codec: &SftpPathCodec,
    old_path: &RemoteFilePath,
    new_path: &RemoteFilePath,
) -> anyhow::Result<Vec<u8>> {
    if let Some(raw) = new_path.raw_path()? {
        return Ok(raw);
    }
    if let Some(old_raw) = old_path.raw_path()?
        && remote_parent(&old_path.display_path) == remote_parent(&new_path.display_path)
        && let Some(name) = new_path.display_path.rsplit('/').next()
    {
        let mut parent = old_raw;
        if let Some(index) = parent.iter().rposition(|byte| *byte == b'/') {
            parent.truncate(index + 1);
            parent.extend_from_slice(&codec.encode_path(name)?);
            return Ok(parent);
        }
    }
    codec.encode_path(&new_path.display_path)
}

pub(super) fn remote_parent(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    trimmed
        .rsplit_once('/')
        .map(|(parent, _)| if parent.is_empty() { "/" } else { parent })
        .unwrap_or(".")
}

pub(super) fn ensure_safe_remote_delete_target(path: &str) -> anyhow::Result<()> {
    let trimmed = path.trim();
    if trimmed.is_empty()
        || matches!(trimmed, "/" | "." | "..")
        || trimmed.split('/').any(|part| part == "..")
    {
        anyhow::bail!("refusing to recursively delete unsafe remote path: {path}");
    }
    Ok(())
}

pub(super) fn format_sftp_permissions(file_type: SftpFileType, mode: u32) -> String {
    let mut output = String::with_capacity(10);
    output.push(match file_type {
        SftpFileType::Directory => 'd',
        SftpFileType::Symlink => 'l',
        _ => '-',
    });
    append_permission_bits(&mut output, mode);
    output
}

pub fn format_permission_bits(mode: u32) -> String {
    let mut output = String::with_capacity(9);
    append_permission_bits(&mut output, mode);
    output
}

fn append_permission_bits(output: &mut String, mode: u32) {
    for (index, shift) in [6, 3, 0].into_iter().enumerate() {
        let bits = (mode >> shift) & 0o7;
        output.push(if bits & 0o4 != 0 { 'r' } else { '-' });
        output.push(if bits & 0o2 != 0 { 'w' } else { '-' });
        let execute = bits & 0o1 != 0;
        let special = match index {
            0 => mode & 0o4000 != 0,
            1 => mode & 0o2000 != 0,
            _ => mode & 0o1000 != 0,
        };
        output.push(match (index, execute, special) {
            (2, true, true) => 't',
            (2, false, true) => 'T',
            (_, true, true) => 's',
            (_, false, true) => 'S',
            (_, true, false) => 'x',
            (_, false, false) => '-',
        });
    }
}

pub(super) fn ensure_remote_text_bytes(bytes: &[u8], max_bytes: u64) -> anyhow::Result<()> {
    if bytes.len() as u64 > max_bytes {
        anyhow::bail!(
            "File is too large to open as text ({} bytes > {} bytes)",
            bytes.len(),
            max_bytes
        );
    }
    if bytes.contains(&0) {
        anyhow::bail!("Only text files can be opened in the internal editor");
    }
    Ok(())
}

pub(super) fn resolve_remote_user_value(
    config: &SshSessionConfig,
    multiplex: Option<SshMultiplexHandle>,
    value: Option<&str>,
) -> anyhow::Result<Option<u32>> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    if let Ok(uid) = value.parse::<u32>() {
        return Ok(Some(uid));
    }
    let output = run_remote_identity_command(
        config,
        multiplex,
        format!("id -u {}", shell_quote(value)),
        "resolve remote user",
    )?;
    Ok(Some(output.trim().parse()?))
}

pub(super) fn resolve_remote_group_value(
    config: &SshSessionConfig,
    multiplex: Option<SshMultiplexHandle>,
    value: Option<&str>,
) -> anyhow::Result<Option<u32>> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    if let Ok(gid) = value.parse::<u32>() {
        return Ok(Some(gid));
    }
    let output = run_remote_identity_command(
        config,
        multiplex,
        format!(
            "getent group {} | awk -F: 'NR==1 {{print $3}}'",
            shell_quote(value)
        ),
        "resolve remote group",
    )?;
    Ok(Some(output.trim().parse()?))
}

pub(super) fn resolve_remote_user_name(
    config: &SshSessionConfig,
    multiplex: Option<SshMultiplexHandle>,
    uid: Option<u32>,
) -> Option<String> {
    let uid = uid?;
    run_remote_identity_command(
        config,
        multiplex,
        format!("getent passwd {uid} | awk -F: 'NR==1 {{print $1}}'"),
        "resolve remote uid",
    )
    .ok()
    .map(|value| value.trim().to_string())
    .filter(|value| !value.is_empty())
}

pub(super) fn resolve_remote_group_name(
    config: &SshSessionConfig,
    multiplex: Option<SshMultiplexHandle>,
    gid: Option<u32>,
) -> Option<String> {
    let gid = gid?;
    run_remote_identity_command(
        config,
        multiplex,
        format!("getent group {gid} | awk -F: 'NR==1 {{print $1}}'"),
        "resolve remote gid",
    )
    .ok()
    .map(|value| value.trim().to_string())
    .filter(|value| !value.is_empty())
}

pub(super) fn resolve_remote_identity_names(
    config: &SshSessionConfig,
    multiplex: Option<SshMultiplexHandle>,
    database: &'static str,
    ids: &[u32],
) -> HashMap<u32, String> {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return HashMap::new();
    }
    let keys = ids.iter().map(u32::to_string).collect::<Vec<_>>().join(" ");
    let Ok(output) = run_remote_identity_command(
        config,
        multiplex,
        format!("getent {database} {keys}"),
        "resolve remote identities",
    ) else {
        return HashMap::new();
    };
    output
        .lines()
        .filter_map(|line| {
            let fields = line.split(':').collect::<Vec<_>>();
            let id = fields.get(2)?.parse().ok()?;
            Some((id, fields.first()?.to_string()))
        })
        .collect()
}

pub(super) fn list_remote_identities(
    config: &SshSessionConfig,
    multiplex: Option<SshMultiplexHandle>,
    kind: SftpIdentityKind,
) -> anyhow::Result<Arc<[SftpRemoteIdentity]>> {
    let database = match kind {
        SftpIdentityKind::Owner => "passwd",
        SftpIdentityKind::Group => "group",
    };
    // Project only the display name and numeric ID before returning over SSH.
    let command = format!(
        r#"getent {database} | awk -F: 'NF>=3 {{print $1 ":" $3}}' | head -c {}"#,
        CATALOG_MAX_BYTES + 1
    );
    let output = identity_service(config, multiplex)?.run_command(command, CATALOG_TIMEOUT)?;
    anyhow::ensure!(
        output.exit_status == Some(0),
        "remote identity lookup failed"
    );
    parse_identity_catalog(&output.stdout)
}

fn parse_identity_catalog(output: &str) -> anyhow::Result<Arc<[SftpRemoteIdentity]>> {
    anyhow::ensure!(
        output.len() <= CATALOG_MAX_BYTES,
        "remote identity catalog exceeded size limit"
    );
    let mut by_id = BTreeMap::new();
    for line in output.lines() {
        let Some((name, id)) = line.split_once(':') else {
            continue;
        };
        let Ok(id) = id.parse::<u32>() else {
            continue;
        };
        if name.is_empty()
            || name.len() > 256
            || name.trim() != name
            || name.chars().any(char::is_control)
        {
            continue;
        }
        by_id.entry(id).or_insert(name);
        if by_id.len() > CATALOG_MAX_ENTRIES {
            by_id.pop_last();
        }
    }
    // An unavailable getent may be followed by a successful head in the pipeline.
    anyhow::ensure!(!by_id.is_empty(), "remote identity catalog unavailable");
    Ok(by_id
        .into_iter()
        .map(|(id, name)| SftpRemoteIdentity {
            id,
            name: name.to_owned(),
        })
        .collect())
}

fn identity_service(
    config: &SshSessionConfig,
    multiplex: Option<SshMultiplexHandle>,
) -> anyhow::Result<SshExecService> {
    match multiplex {
        Some(handle) => SshExecService::with_multiplex(config.clone(), handle),
        None => Ok(SshExecService::new(config.clone())),
    }
}

fn run_remote_identity_command(
    config: &SshSessionConfig,
    multiplex: Option<SshMultiplexHandle>,
    command: String,
    context: &'static str,
) -> anyhow::Result<String> {
    let service = identity_service(config, multiplex)?;
    let output = service.run_command(command, IDENTITY_LOOKUP_TIMEOUT)?;
    let status = output.exit_status.unwrap_or(1);
    if status != 0 {
        anyhow::bail!("{context} failed: {}", output.stderr.trim());
    }
    Ok(output.stdout)
}

fn shell_quote(value: &str) -> String {
    if value.is_empty() {
        return "''".to_string();
    }
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::{CATALOG_MAX_BYTES, CATALOG_MAX_ENTRIES, parse_identity_catalog};
    use std::fmt::Write as _;

    #[test]
    fn permission_preview_includes_special_bits_and_execute_flags() {
        assert_eq!(super::format_permission_bits(0o644), "rw-r--r--");
        assert_eq!(super::format_permission_bits(0o7644), "rwSr-Sr-T");
        assert_eq!(super::format_permission_bits(0o7755), "rwsr-sr-t");
    }

    #[test]
    fn catalog_rejects_malformed_rows_and_keeps_first_name_per_id() {
        let input = format!(
            "user:1001\nalias:1001\nroot:0\n运营:12\n:x\n:1\nbad:4294967296\nb\tad:5\nbad:6:x\n{}:7\n",
            "x".repeat(257)
        );
        let items = parse_identity_catalog(&input).unwrap();
        assert_eq!(
            items
                .iter()
                .map(|item| (item.id, item.name.as_str()))
                .collect::<Vec<_>>(),
            [(0, "root"), (12, "运营"), (1001, "user")]
        );
        assert!(parse_identity_catalog("not an identity\n").is_err());
    }

    #[test]
    fn catalog_limits_bytes_and_keeps_low_ids_from_unsorted_input() {
        let mut data = String::new();
        for id in (0..=CATALOG_MAX_ENTRIES).rev() {
            writeln!(data, "user{id}:{id}").unwrap();
        }
        let items = parse_identity_catalog(&data).unwrap();
        assert_eq!(items.len(), CATALOG_MAX_ENTRIES);
        assert_eq!(items[0].id, 0);
        assert_eq!(items.last().unwrap().id as usize, CATALOG_MAX_ENTRIES - 1);
        data.push_str(&" ".repeat(CATALOG_MAX_BYTES));
        assert!(parse_identity_catalog(&data).is_err());
    }
}
