//! Incremental visible text extraction for output observers, independent of snapshots.
use alacritty_terminal::vte::{Parser, Perform};

#[derive(Default)]
pub struct ObservedText {
    parser: Parser,
    // A printable chunk may still be part of an earlier OSC, DCS or CSI sequence.
    stream: crate::plain_text::PlainTextStream,
}

impl ObservedText {
    pub fn feed(&mut self, text: &str, mut output: impl FnMut(&str)) {
        struct Sink<'a, F>(&'a mut F);
        impl<F: FnMut(&str)> Perform for Sink<'_, F> {
            fn print(&mut self, c: char) {
                let mut bytes = [0; 4];
                self.0(c.encode_utf8(&mut bytes));
            }
            fn execute(&mut self, byte: u8) {
                match byte {
                    b'\r' => self.0("\r"),
                    b'\n' => self.0("\n"),
                    b'\t' => self.0("\t"),
                    _ => {}
                }
            }
        }
        if self.stream.is_ground() && is_plain_text(text) {
            if !text.is_empty() {
                output(text);
            }
            return;
        }
        self.parser.advance(&mut Sink(&mut output), text.as_bytes());
        self.stream.advance(text.as_bytes());
    }
}

/// Plain visible ASCII: no escape byte and no control byte that the sink would
/// drop or act on beyond the three it forwards.
///
/// Word-at-a-time so a multi-hundred-megabyte flood spends milliseconds here
/// instead of the per-byte iterator it used to walk.
fn is_plain_text(text: &str) -> bool {
    const ONES: u64 = 0x0101_0101_0101_0101;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let (chunks, tail) = text.as_bytes().as_chunks::<8>();
    for chunk in chunks {
        let word = u64::from_le_bytes(*chunk);
        // Any byte with the high bit set is non-ASCII.
        if word & HIGH != 0 {
            return false;
        }
        if has_byte_below(word, 0x20) || has_zero_byte(word ^ (ONES * 0x7f)) {
            for &byte in chunk {
                if !matches!(byte, 0x20..=0x7e | b'\t' | b'\n' | b'\r') {
                    return false;
                }
            }
        }
    }
    tail.iter()
        .all(|byte| matches!(byte, 0x20..=0x7e | b'\t' | b'\n' | b'\r'))
}

/// Whether any of the eight bytes in `word` is below `limit` (classic SWAR test).
#[inline]
fn has_byte_below(word: u64, limit: u8) -> bool {
    const ONES: u64 = 0x0101_0101_0101_0101;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    word.wrapping_sub(ONES * u64::from(limit)) & !word & HIGH != 0
}

/// Whether any of the eight bytes in `word` is zero.
#[inline]
fn has_zero_byte(word: u64) -> bool {
    const ONES: u64 = 0x0101_0101_0101_0101;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    word.wrapping_sub(ONES) & !word & HIGH != 0
}

#[cfg(test)]
mod tests {
    use super::{ObservedText, is_plain_text};

    #[test]
    fn split_control_sequences_hide_payloads_and_preserve_unicode_text() {
        let mut parser = ObservedText::default();
        let mut visible = String::new();
        for part in [
            "\x1b]0;hidden",
            " title\x1b",
            "\\\x1b[3",
            "1m中",
            "文\x1b[0m\r\nready",
        ] {
            parser.feed(part, |text| visible.push_str(text));
        }
        assert_eq!(visible, "中文\r\nready");
    }

    #[test]
    fn printable_chunks_inside_control_sequences_are_not_observed() {
        for chunks in [
            ["\x1b]0;title", "user", "name:", "\x07ready"],
            ["\x1b[3", "1", "2", "mready"],
            ["\x1bPq", "part", "password:", "\x1b\\ready"],
            ["\x1b_", "part", "prompt", "\x1b\\ready"],
        ] {
            let mut parser = ObservedText::default();
            let mut visible = String::new();
            for chunk in chunks {
                parser.feed(chunk, |s| visible.push_str(s));
            }
            assert_eq!(visible, "ready", "{chunks:?}");
        }
    }

    #[test]
    fn plain_text_reaches_the_observer_unchanged() {
        let mut parser = ObservedText::default();
        let mut visible = String::new();
        for part in ["one\r\n", "two\r\n", "three"] {
            parser.feed(part, |text| visible.push_str(text));
        }
        assert_eq!(visible, "one\r\ntwo\r\nthree");
    }

    #[test]
    fn plain_text_classifier_handles_word_boundaries_and_controls() {
        assert!(is_plain_text("12345678abcdefgh\r\n\t"));
        assert!(!is_plain_text("1234567\x1b"));
        assert!(!is_plain_text("1234567\u{7f}"));
        assert!(!is_plain_text("1234567\u{80}"));
        assert!(!is_plain_text("1234567\x08"));
    }
}
