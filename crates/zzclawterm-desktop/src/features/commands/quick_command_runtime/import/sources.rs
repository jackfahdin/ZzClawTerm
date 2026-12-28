//! Acquire import files before invoking core parsers.
use crate::models::QuickCommandImportPathPromptKind;
use std::io::Read;
use zzclawterm_core::quick_command_import::{
    ImportConfig, MAX_QUICK_COMMAND_IMPORT_BYTES, decode_text, ensure_quick_command_import_size,
    parse_windterm_quickbar, parse_xshell_quick_buttons_content, parse_zzclawterm_import,
};

pub(super) fn parse_quick_commands_from_path(
    kind: QuickCommandImportPathPromptKind,
    path: &std::path::Path,
) -> Result<ImportConfig, String> {
    let import_config = match kind {
        QuickCommandImportPathPromptKind::ZzClawTermJson => {
            let raw = read_quick_command_import_text(path)?;
            parse_zzclawterm_import(&raw)?
        }
        QuickCommandImportPathPromptKind::WindTermQuickbar => {
            let raw = read_quick_command_import_text(path)?;
            parse_windterm_quickbar(&raw)?
        }
        QuickCommandImportPathPromptKind::XshellXts => parse_xshell_xts_quick_buttons(path)?,
    };
    if import_config.is_empty() {
        return Err("No valid quick commands found in import file".to_string());
    }
    Ok(import_config)
}

pub(super) fn parse_xshell_xts_quick_buttons(
    path: &std::path::Path,
) -> Result<ImportConfig, String> {
    let metadata = std::fs::metadata(path).map_err(|error| error.to_string())?;
    ensure_quick_command_import_size(metadata.len(), "import file")?;
    let file = std::fs::File::open(path)
        .map_err(|error| format!("Cannot open Xshell XTS file: {error}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|error| format!("Invalid ZIP/XTS file: {error}"))?;

    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| format!("ZIP entry error: {error}"))?;
        let entry_path = decode_text(entry.name_raw()).replace('\\', "/");
        let normalized_path = entry_path.trim_start_matches("./").trim_start_matches('/');
        let lookup_path = normalized_path.to_ascii_lowercase();
        if lookup_path != "xsl/quickbutton files/commands.qbl"
            && !lookup_path.ends_with("/xsl/quickbutton files/commands.qbl")
        {
            continue;
        }

        ensure_quick_command_import_size(entry.size(), &entry_path)?;
        let raw = read_import_payload(entry, &entry_path)?;
        return Ok(parse_xshell_quick_buttons_content(&decode_text(&raw)));
    }

    Err("Xshell quick button file not found: xsl/QuickButton Files/commands.qbl".to_string())
}

fn read_quick_command_import_text(path: &std::path::Path) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    String::from_utf8(read_import_payload(file, "import file")?).map_err(|error| error.to_string())
}

fn read_import_payload(reader: impl Read, label: &str) -> Result<Vec<u8>, String> {
    let mut raw = Vec::new();
    reader
        .take(MAX_QUICK_COMMAND_IMPORT_BYTES + 1)
        .read_to_end(&mut raw)
        .map_err(|error| format!("Failed to read {label}: {error}"))?;
    ensure_quick_command_import_size(raw.len() as u64, label)?;
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::{MAX_QUICK_COMMAND_IMPORT_BYTES, read_import_payload};

    #[test]
    fn oversized_stream_is_rejected_without_consuming_the_rest() {
        let mut source =
            std::io::Cursor::new(vec![0; MAX_QUICK_COMMAND_IMPORT_BYTES as usize + 20]);
        assert!(read_import_payload(&mut source, "commands").is_err());
        assert_eq!(source.position(), MAX_QUICK_COMMAND_IMPORT_BYTES + 1);
    }
}
