use std::borrow::Cow;
use std::io;

use crate::ftp::config::FtpFilenameEncodingMode;
use suppaftp::Encoding as SuppaEncoding;
use zzclawterm_core::character_encoding::CharacterEncoding;

/// Bridges ZzClawTerm's shared character catalog to suppaftp's command/list encoding hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FtpEncoding(pub CharacterEncoding);

impl SuppaEncoding for FtpEncoding {
    fn decode(&self, bytes: &[u8]) -> String {
        let (text, _, _) = self.0.codec().decode(bytes);
        text.into_owned()
    }

    fn encode(&self, text: &str) -> io::Result<Vec<u8>> {
        self.0.encode(text).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "text is not representable in the FTP filename encoding",
            )
        })
    }
}

// Windows-1252 accepts almost any input. Keep it when configured, but never
// use it to infer a different codec from unrecognized multibyte names.
const LISTING_FALLBACKS: [CharacterEncoding; 6] = [
    CharacterEncoding::Utf8,
    CharacterEncoding::Gbk,
    CharacterEncoding::Gb18030,
    CharacterEncoding::Big5,
    CharacterEncoding::ShiftJis,
    CharacterEncoding::EucKr,
];

fn decode_strict(bytes: &[u8], encoding: CharacterEncoding) -> Option<Cow<'_, str>> {
    encoding
        .codec()
        .decode_without_bom_handling_and_without_replacement(bytes)
}

fn fallback(bytes: &[u8], current: CharacterEncoding) -> Option<(Cow<'_, str>, CharacterEncoding)> {
    LISTING_FALLBACKS
        .into_iter()
        .filter(|candidate| *candidate != current)
        .find_map(|candidate| {
            let text = decode_strict(bytes, candidate)?;
            // A decoder may accept a wider range than the matching encoder.
            // Commands must be able to send the same pathname bytes back.
            let round_trips = candidate.encode_cow(&text).ok()?.as_ref() == bytes;
            round_trips.then_some((text, candidate))
        })
}

/// Prefer the negotiated codec for ambiguous listings. Only auto mode can
/// override it or recover the readable lines of a partially corrupt listing.
pub(super) fn decode_listing(
    bytes: &[u8],
    current: CharacterEncoding,
    mode: FtpFilenameEncodingMode,
) -> Option<(Cow<'_, str>, CharacterEncoding)> {
    let bytes = if current == CharacterEncoding::Utf8 || mode == FtpFilenameEncodingMode::Auto {
        bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)
    } else {
        bytes
    };
    if let Some(text) = decode_strict(bytes, current) {
        return Some((text, current));
    }
    if mode != FtpFilenameEncodingMode::Auto {
        return None;
    }
    if let Some(listing) = fallback(bytes, current) {
        return Some(listing);
    }

    let mut recovered = String::new();
    let mut detected = None;
    for line in bytes.split(|byte| *byte == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        let preferred = detected.unwrap_or(current);
        let Some((text, codec)) = decode_strict(line, preferred)
            .map(|text| (text, preferred))
            .or_else(|| fallback(line, preferred))
        else {
            continue;
        };
        // A leading ASCII entry gives no evidence about later filenames.
        if !line.is_ascii() {
            detected.get_or_insert(codec);
        }
        recovered.push_str(&text);
        recovered.push('\n');
    }
    (!recovered.is_empty()).then(|| (Cow::Owned(recovered), detected.unwrap_or(current)))
}

/// Returns the host's native filename encoding.
///
/// Windows uses the ANSI code page. Unix-like systems use the locale encoding and
/// fall back to UTF-8 when no usable locale is configured.
pub fn system_filename_encoding() -> CharacterEncoding {
    #[cfg(windows)]
    {
        // SAFETY: GetACP has no preconditions and does not retain pointers.
        let code_page = unsafe { windows_sys::Win32::Globalization::GetACP() };
        encoding_for_windows_code_page(code_page).unwrap_or(CharacterEncoding::Utf8)
    }
    #[cfg(unix)]
    {
        locale_filename_encoding().unwrap_or(CharacterEncoding::Utf8)
    }
    #[cfg(not(any(windows, unix)))]
    {
        CharacterEncoding::Utf8
    }
}

/// Maps a Windows ANSI code page to the supported filename encodings.
pub fn encoding_for_windows_code_page(code_page: u32) -> Option<CharacterEncoding> {
    match code_page {
        65001 => Some(CharacterEncoding::Utf8),
        1252 => Some(CharacterEncoding::Windows1252),
        936 => Some(CharacterEncoding::Gbk),
        54936 => Some(CharacterEncoding::Gb18030),
        950 => Some(CharacterEncoding::Big5),
        932 => Some(CharacterEncoding::ShiftJis),
        949 => Some(CharacterEncoding::EucKr),
        _ => None,
    }
}

/// Reads the locale encoding on Unix-like systems.
pub fn locale_filename_encoding() -> Option<CharacterEncoding> {
    for key in ["LC_ALL", "LC_CTYPE", "LANG"] {
        let Ok(value) = std::env::var(key) else {
            continue;
        };
        if value.trim().is_empty() {
            continue;
        }
        if let Some(encoding) = encoding_from_locale(&value) {
            return Some(encoding);
        }
    }
    None
}

/// Parses `ll_CC.encoding@modifier` into a supported encoding.
pub fn encoding_from_locale(locale: &str) -> Option<CharacterEncoding> {
    let locale = locale.split('@').next().unwrap_or(locale).trim();
    if locale.is_empty() || locale.eq_ignore_ascii_case("C") || locale.eq_ignore_ascii_case("POSIX")
    {
        return None;
    }
    let encoding = locale
        .rsplit_once('.')
        .map(|(_, encoding)| encoding)
        .unwrap_or(locale)
        .trim()
        .replace('_', "-")
        .to_ascii_uppercase();
    match encoding.as_str() {
        "UTF-8" | "UTF8" => Some(CharacterEncoding::Utf8),
        "WINDOWS-1252" | "WINDOWS1252" | "CP1252" | "ISO-8859-1" | "ISO8859-1" | "LATIN1" => {
            Some(CharacterEncoding::Windows1252)
        }
        "GBK" | "GB2312" | "CP936" => Some(CharacterEncoding::Gbk),
        "GB18030" => Some(CharacterEncoding::Gb18030),
        "BIG5" | "BIG5-HKSCS" => Some(CharacterEncoding::Big5),
        "SHIFT-JIS" | "SHIFTJIS" | "SJIS" => Some(CharacterEncoding::ShiftJis),
        "EUC-KR" | "EUCKR" => Some(CharacterEncoding::EucKr),
        "US-ASCII" | "ASCII" | "ANSI-X3.4-1968" => Some(CharacterEncoding::Utf8),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        FtpEncoding, decode_listing, encoding_for_windows_code_page, encoding_from_locale,
        system_filename_encoding,
    };
    use crate::ftp::config::FtpFilenameEncodingMode;
    use suppaftp::Encoding as SuppaEncoding;
    use zzclawterm_core::character_encoding::CharacterEncoding;

    #[test]
    fn windows_code_pages_map_to_supported_encodings() {
        assert_eq!(
            encoding_for_windows_code_page(936),
            Some(CharacterEncoding::Gbk)
        );
        assert_eq!(
            encoding_for_windows_code_page(932),
            Some(CharacterEncoding::ShiftJis)
        );
        assert_eq!(
            encoding_for_windows_code_page(949),
            Some(CharacterEncoding::EucKr)
        );
        assert_eq!(
            encoding_for_windows_code_page(950),
            Some(CharacterEncoding::Big5)
        );
        assert_eq!(
            encoding_for_windows_code_page(65001),
            Some(CharacterEncoding::Utf8)
        );
        assert_eq!(
            encoding_for_windows_code_page(1252),
            Some(CharacterEncoding::Windows1252)
        );
        assert_eq!(encoding_for_windows_code_page(437), None);
    }

    #[test]
    fn locales_map_to_supported_encodings() {
        assert_eq!(
            encoding_from_locale("zh_CN.GBK"),
            Some(CharacterEncoding::Gbk)
        );
        assert_eq!(
            encoding_from_locale("en_US.UTF-8"),
            Some(CharacterEncoding::Utf8)
        );
        assert_eq!(
            encoding_from_locale("en_US.ISO-8859-1"),
            Some(CharacterEncoding::Windows1252)
        );
        assert_eq!(
            encoding_from_locale("ja_JP.SJIS@modifier"),
            Some(CharacterEncoding::ShiftJis)
        );
        assert_eq!(
            encoding_from_locale("ko_KR.EUC-KR"),
            Some(CharacterEncoding::EucKr)
        );
        assert_eq!(encoding_from_locale("C"), None);
        assert_eq!(encoding_from_locale("POSIX"), None);
        assert_eq!(encoding_from_locale(""), None);
    }

    #[test]
    fn ftp_encoding_round_trips_and_rejects_unrepresentable_commands() {
        let encoding = FtpEncoding(CharacterEncoding::Windows1252);
        assert_eq!(encoding.decode(b"caf\xe9.txt"), "café.txt");
        assert_eq!(encoding.encode("café.txt").unwrap(), b"caf\xe9.txt");
        assert!(encoding.encode("中").is_err());
    }

    #[test]
    fn system_encoding_is_always_supported() {
        assert!(CharacterEncoding::ALL.contains(&system_filename_encoding()));
    }

    #[test]
    fn auto_listing_uses_the_first_valid_encoding_in_both_directions() {
        let auto = FtpFilenameEncodingMode::Auto;
        let gbk = CharacterEncoding::Gbk.encode("文档.txt").unwrap();
        let (text, encoding) = decode_listing(&gbk, CharacterEncoding::Utf8, auto).unwrap();
        assert_eq!(text, "文档.txt");
        assert_eq!(encoding, CharacterEncoding::Gbk);
        let utf8 = "新建文件夹".as_bytes();
        let (text, encoding) = decode_listing(utf8, CharacterEncoding::Gbk, auto).unwrap();
        assert_eq!(text, "新建文件夹");
        assert_eq!(encoding, CharacterEncoding::Utf8);
        // An ambiguous sequence still belongs to the configured code page.
        let (_, encoding) = decode_listing("é".as_bytes(), CharacterEncoding::Gbk, auto).unwrap();
        assert_eq!(encoding, CharacterEncoding::Gbk);
        let (_, encoding) = decode_listing(b"", CharacterEncoding::Utf8, auto).unwrap();
        assert_eq!(encoding, CharacterEncoding::Utf8);
    }

    #[test]
    fn recovery_skips_bad_names_and_uses_non_ascii_evidence_for_commands() {
        let auto = FtpFilenameEncodingMode::Auto;
        let mut bytes = b"type=dir; sub\r\ntype=file; \xff\xff\xff\r\n".to_vec();
        bytes.extend_from_slice(
            &CharacterEncoding::Gbk
                .encode("type=file; 文档.txt\r\n")
                .unwrap(),
        );
        let (text, encoding) = decode_listing(&bytes, CharacterEncoding::Utf8, auto).unwrap();
        assert_eq!(
            text.lines().collect::<Vec<_>>(),
            ["type=dir; sub", "type=file; 文档.txt"]
        );
        assert_eq!(encoding, CharacterEncoding::Gbk);
        assert!(decode_listing(b"\xff\xff\xff\r\n", CharacterEncoding::Utf8, auto).is_none());
        assert!(
            decode_listing(
                &bytes,
                CharacterEncoding::Utf8,
                FtpFilenameEncodingMode::Utf8
            )
            .is_none()
        );
    }
}
