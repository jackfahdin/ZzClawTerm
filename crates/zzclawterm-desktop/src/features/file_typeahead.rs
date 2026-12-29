use std::time::{Duration, Instant};

pub(crate) const TYPEAHEAD_TIMEOUT: Duration = Duration::from_millis(700);

#[derive(Default)]
pub(crate) struct FileTypeaheadState {
    query: String,
    last_input: Option<Instant>,
    last_text: Option<String>,
}

impl FileTypeaheadState {
    pub(crate) fn clear(&mut self) {
        self.query.clear();
        self.last_input = None;
        self.last_text = None;
    }

    pub(crate) fn query(&self) -> &str {
        &self.query
    }

    /// Match only the visible projection. Repeating a single key cycles; a
    /// longer prefix first tries to refine the row that is already focused.
    pub(crate) fn select<T>(
        &mut self,
        text: &str,
        now: Instant,
        rows: &[T],
        current: Option<usize>,
        name: impl Fn(&T) -> Option<&str>,
    ) -> Option<usize> {
        if rows.is_empty() {
            self.clear();
            return None;
        }
        let previous_len = self.query.len();
        let restarted = self.push(text, now);
        let start = if restarted {
            0
        } else {
            current.map_or(0, |index| {
                index + usize::from(self.query.len() == previous_len)
            })
        };
        let find = |start: usize, query: &str| {
            (0..rows.len())
                .map(|offset| (start + offset) % rows.len())
                .find(|&index| {
                    name(&rows[index]).is_some_and(|label| name_matches_prefix(label, query))
                })
        };
        let matched = find(start, self.query());
        if matched.is_some() || restarted || self.query.len() == previous_len {
            return matched;
        }
        // A failed refinement may be the first key of another filename.
        self.clear();
        self.push(text, now);
        find(0, self.query())
    }

    pub(crate) fn push(&mut self, text: &str, now: Instant) -> bool {
        let restarted = self
            .last_input
            .is_none_or(|last| now.duration_since(last) > TYPEAHEAD_TIMEOUT);
        if restarted {
            self.query.clear();
        }
        let normalized = text.to_lowercase();
        let repeated_single_character = !restarted
            && normalized.chars().count() == 1
            && self.last_text.as_deref() == Some(normalized.as_str())
            && self.query == normalized;
        if !repeated_single_character {
            self.query.push_str(&normalized);
        }
        self.last_input = Some(now);
        self.last_text = Some(normalized);
        restarted
    }
}

pub(crate) fn name_matches_prefix(name: &str, query: &str) -> bool {
    name.to_lowercase().starts_with(query)
}

#[cfg(test)]
mod tests {
    use super::{FileTypeaheadState, TYPEAHEAD_TIMEOUT, name_matches_prefix};
    use std::time::{Duration, Instant};

    #[test]
    fn query_accumulates_until_timeout() {
        let now = Instant::now();
        let mut state = FileTypeaheadState::default();
        assert!(state.push("A", now));
        assert!(!state.push("b", now + Duration::from_millis(100)));
        assert_eq!(state.query(), "ab");
        assert!(state.push(
            "c",
            now + Duration::from_millis(100) + TYPEAHEAD_TIMEOUT + Duration::from_millis(1)
        ));
        assert_eq!(state.query(), "c");
    }

    #[test]
    fn repeated_character_keeps_prefix_for_cycling() {
        let now = Instant::now();
        let mut state = FileTypeaheadState::default();
        assert!(state.push("a", now));
        assert!(!state.push("a", now + Duration::from_millis(100)));
        assert_eq!(state.query(), "a");
    }

    #[test]
    fn selection_refines_cycles_wraps_and_skips_synthetic_rows() {
        let now = Instant::now();
        let mut state = FileTypeaheadState::default();
        let rows = [None, Some("alpha"), Some("alpine"), Some("Beta")];
        let mut select = |text, current| state.select(text, now, &rows, current, |name| *name);
        assert_eq!(select("A", None), Some(1));
        assert_eq!(select("a", Some(1)), Some(2));
        assert_eq!(select("a", Some(2)), Some(1));
        assert_eq!(select("l", Some(1)), Some(1));
        assert_eq!(select("b", Some(1)), Some(3));
        assert_eq!(select("x", Some(3)), None);
    }

    #[test]
    fn matching_is_case_insensitive_and_prefix_based() {
        assert!(name_matches_prefix("Config.yaml", "con"));
        assert!(!name_matches_prefix("my-config.yaml", "con"));
    }
}
