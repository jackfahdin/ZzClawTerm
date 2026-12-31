//! Bounded, linear-time bypass output matcher for passive terminal triggers.

use crate::terminal_macro::trigger::{TriggerMatchMode, compile_trigger_pattern};

/// Maximum retained sliding tail per session for trigger pattern matching.
pub const TRIGGER_TAP_WINDOW_BYTES: usize = 4 * 1024;

#[derive(Clone, PartialEq, Eq)]
pub struct TriggerMatcherSpec {
    pub rule_id: String,
    pub match_mode: TriggerMatchMode,
    pub pattern: String,
    pub case_sensitive: bool,
    pub ignore_alternate_screen: bool,
}

impl std::fmt::Debug for TriggerMatcherSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TriggerMatcherSpec")
            .field("match_mode", &self.match_mode)
            .field("pattern_bytes", &self.pattern.len())
            .field("case_sensitive", &self.case_sensitive)
            .field("ignore_alternate_screen", &self.ignore_alternate_screen)
            .finish()
    }
}

struct CompiledTriggerEntry {
    rule_id: String,
    pattern: regex::Regex,
    ignore_alternate_screen: bool,
    /// Monotonic absolute byte cursor already consumed by this rule.
    consumed_cursor: u64,
}

pub struct TriggerTapEngine {
    rules: Vec<CompiledTriggerEntry>,
    buffer: String,
    /// Absolute byte offset corresponding to `buffer[0]`.
    buffer_start: u64,
}

impl std::fmt::Debug for TriggerTapEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TriggerTapEngine")
            .field("rules", &self.rules.len())
            .field("buffer_bytes", &self.buffer.len())
            .field("buffer_start", &self.buffer_start)
            .finish()
    }
}

impl TriggerTapEngine {
    pub fn compile(specs: &[TriggerMatcherSpec]) -> Self {
        let mut rules = Vec::with_capacity(specs.len());
        for spec in specs {
            let Ok(pattern) =
                compile_trigger_pattern(&spec.pattern, spec.match_mode, spec.case_sensitive)
            else {
                continue;
            };
            rules.push(CompiledTriggerEntry {
                rule_id: spec.rule_id.clone(),
                pattern,
                ignore_alternate_screen: spec.ignore_alternate_screen,
                consumed_cursor: 0,
            });
        }
        Self {
            rules,
            buffer: String::new(),
            buffer_start: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Discards buffered partial output without moving cursors backward.
    pub fn reset_buffer(&mut self) {
        let end = self.buffer_end();
        self.buffer.clear();
        self.buffer_start = end;
        for rule in &mut self.rules {
            if rule.consumed_cursor < end {
                rule.consumed_cursor = end;
            }
        }
    }

    fn buffer_end(&self) -> u64 {
        self.buffer_start.saturating_add(self.buffer.len() as u64)
    }

    /// Report each rule at most once for a chunk. A second occurrence in the
    /// same chunk must not be replayed when unrelated output arrives later.
    pub fn push(&mut self, mut text: &str, alternate_screen: bool) -> Vec<String> {
        if self.rules.is_empty() {
            return Vec::new();
        }
        let mut matched = Vec::new();
        if alternate_screen {
            let end = self.buffer_end();
            for rule in &mut self.rules {
                if rule.ignore_alternate_screen {
                    rule.consumed_cursor = end;
                }
            }
        }
        while !text.is_empty() {
            let cut = text.floor_char_boundary(TRIGGER_TAP_WINDOW_BYTES.min(text.len()));
            let (part, remaining) = text.split_at(cut);
            text = remaining;
            self.buffer.push_str(part);
            let end = self.buffer_end();
            for rule in &mut self.rules {
                if alternate_screen && rule.ignore_alternate_screen {
                    rule.consumed_cursor = end;
                    continue;
                }
                let start = rule.consumed_cursor.saturating_sub(self.buffer_start) as usize;
                if rule.pattern.find_at(&self.buffer, start).is_some() {
                    rule.consumed_cursor = end;
                    if !matched.contains(&rule.rule_id) {
                        matched.push(rule.rule_id.clone());
                    }
                }
            }
            self.trim_buffer();
        }
        matched
    }

    fn trim_buffer(&mut self) {
        if self.buffer.len() <= TRIGGER_TAP_WINDOW_BYTES {
            return;
        }
        let excess = self.buffer.len() - TRIGGER_TAP_WINDOW_BYTES;
        let cut = self.buffer.ceil_char_boundary(excess);
        self.buffer.drain(..cut);
        self.buffer_start = self.buffer_start.saturating_add(cut as u64);
    }
}

#[cfg(test)]
mod tests {
    use crate::automation::trigger_matcher::{
        TRIGGER_TAP_WINDOW_BYTES, TriggerMatcherSpec, TriggerTapEngine,
    };
    use crate::terminal_macro::trigger::TriggerMatchMode;

    #[test]
    fn incremental_chunks_match_once_and_advance_cursor() {
        let mut engine = TriggerTapEngine::compile(&[TriggerMatcherSpec {
            rule_id: "pager".into(),
            match_mode: TriggerMatchMode::Text,
            pattern: "--More--".into(),
            case_sensitive: false,
            ignore_alternate_screen: true,
        }]);
        assert!(engine.push("line 1\n--Mo", false).is_empty());
        assert_eq!(engine.push("re-- ", false), vec!["pager"]);
        // Subsequent unrelated bytes must not re-match the already consumed token.
        assert!(engine.push("more output\n", false).is_empty());
        // A fresh occurrence matches again.
        assert_eq!(engine.push("--MORE--", false), vec!["pager"]);
    }

    #[test]
    fn alternate_screen_skips_protected_rules_and_advances_cursor() {
        let mut engine = TriggerTapEngine::compile(&[
            TriggerMatcherSpec {
                rule_id: "tui-safe".into(),
                match_mode: TriggerMatchMode::Text,
                pattern: "--More--".into(),
                case_sensitive: true,
                ignore_alternate_screen: true,
            },
            TriggerMatcherSpec {
                rule_id: "always".into(),
                match_mode: TriggerMatchMode::Text,
                pattern: "--More--".into(),
                case_sensitive: true,
                ignore_alternate_screen: false,
            },
        ]);
        assert_eq!(engine.push("--More--", true), vec!["always"]);
        // Leaving alternate screen must not retroactively fire on text printed inside TUI.
        assert!(engine.push("done", false).is_empty());
    }

    #[test]
    fn oversized_chunks_preserve_utf8_boundaries_and_match_tail() {
        let mut engine = TriggerTapEngine::compile(&[TriggerMatcherSpec {
            rule_id: "tail".into(),
            match_mode: TriggerMatchMode::Regex,
            pattern: r"继续\? \[y/n\]".into(),
            case_sensitive: false,
            ignore_alternate_screen: true,
        }]);
        let mut payload = "中".repeat(TRIGGER_TAP_WINDOW_BYTES);
        payload.push_str("继续? [Y/N]");
        assert_eq!(engine.push(&payload, false), vec!["tail"]);
    }

    #[test]
    fn a_large_chunk_cannot_hide_a_prompt_or_replay_repeated_matches() {
        let mut engine = TriggerTapEngine::compile(&[TriggerMatcherSpec {
            rule_id: "prompt".into(),
            match_mode: TriggerMatchMode::Text,
            pattern: "Ready?".into(),
            case_sensitive: true,
            ignore_alternate_screen: true,
        }]);
        let payload = format!("Ready? Ready? {}", "中".repeat(TRIGGER_TAP_WINDOW_BYTES));
        assert_eq!(engine.push(&payload, false), vec!["prompt"]);
        assert!(engine.push("done", false).is_empty());
        assert_eq!(engine.push("Ready? Ready?", false), vec!["prompt"]);
        assert!(engine.push("done", false).is_empty());
        assert!(engine.buffer.len() <= TRIGGER_TAP_WINDOW_BYTES);
        assert!(engine.push("Rea", false).is_empty());
        assert!(engine.push("", true).is_empty());
        assert!(engine.push("dy?", false).is_empty());
    }

    #[test]
    fn reset_buffer_discards_half_line_across_reconnect() {
        let mut engine = TriggerTapEngine::compile(&[TriggerMatcherSpec {
            rule_id: "prompt".into(),
            match_mode: TriggerMatchMode::Text,
            pattern: "Proceed? [y/n]".into(),
            case_sensitive: true,
            ignore_alternate_screen: true,
        }]);
        assert!(engine.push("Proceed? ", false).is_empty());
        engine.reset_buffer();
        assert!(engine.push("[y/n]", false).is_empty());
    }
}
