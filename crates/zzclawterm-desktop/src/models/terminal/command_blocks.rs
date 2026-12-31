use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use zzclawterm_terminal::TerminalSnapshot;
use zzclawterm_terminal::command_blocks::{CommandBlock, CommandBlockId};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TerminalCommandBlockState {
    pub selected: Option<CommandBlockId>,
    pub collapsed: BTreeSet<CommandBlockId>,
    /// Session-local annotations keyed by the stable command-block identity.
    notes: BTreeMap<CommandBlockId, CommandNote>,
    note_revision: u64,
    /// Validation tags for requested folds, owned by this presentation state.
    collapsed_revisions: BTreeMap<CommandBlockId, u64>,
}

#[derive(Clone, Default, PartialEq, Eq)]
struct CommandNote {
    text: Arc<str>,
    line: Option<usize>,
    preview: Arc<str>,
    output_lines: usize,
    complete: bool,
}

impl std::fmt::Debug for CommandNote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandNote")
            .field("line", &self.line)
            .field("output_lines", &self.output_lines)
            .field("complete", &self.complete)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub(crate) struct CommandNoteEntry {
    pub id: CommandBlockId,
    pub line: usize,
    pub note: Arc<str>,
    pub preview: Arc<str>,
    pub output_lines: usize,
    pub complete: bool,
    pub collapsed: bool,
}

impl CommandNote {
    fn observe(&mut self, block: &CommandBlock, snapshot: &TerminalSnapshot) -> bool {
        let mut changed = self.line != Some(block.rows.start)
            || self.complete != block.complete
            || self.output_lines != block.output_lines;
        if self.preview.is_empty() || !self.complete {
            let start = snapshot
                .total_rows
                .saturating_sub(snapshot.display_offset)
                .saturating_sub(snapshot.row_count());
            if let Some(row) = block
                .rows
                .start
                .checked_sub(start)
                .and_then(|row| snapshot.row(row))
            {
                let text = row.text.trim();
                let end = text
                    .char_indices()
                    .nth(256)
                    .map_or(text.len(), |(index, _)| index);
                if end > 0 && self.preview.as_ref() != &text[..end] {
                    self.preview = Arc::from(&text[..end]);
                    changed = true;
                }
            }
        }
        self.line = Some(block.rows.start);
        self.complete = block.complete;
        self.output_lines = block.output_lines;
        changed
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum CommandBlockAction {
    Select(CommandBlockId),
    Toggle(CommandBlockId),
}

/// Late worker frames may still carry folds after the user disables the rail.
/// Keep their physical rows and no-wrap index, but remove the obsolete projection.
pub(crate) fn expanded_command_snapshot(
    mut snapshot: std::sync::Arc<zzclawterm_terminal::TerminalSnapshot>,
) -> std::sync::Arc<zzclawterm_terminal::TerminalSnapshot> {
    if snapshot
        .display_rows
        .as_ref()
        .is_some_and(|index| index.has_folds())
    {
        std::sync::Arc::make_mut(&mut snapshot).display_rows = None;
    }
    snapshot
}

impl TerminalCommandBlockState {
    pub fn note(&self, id: CommandBlockId) -> Option<&str> {
        self.notes.get(&id).map(|note| note.text.as_ref())
    }

    pub fn note_count(&self) -> usize {
        self.notes.len()
    }

    pub fn note_revision(&self) -> u64 {
        self.note_revision
    }

    pub fn set_note(&mut self, id: CommandBlockId, note: &str) {
        let text = note.trim();
        if text.is_empty() {
            self.notes.remove(&id);
        } else {
            self.notes.entry(id).or_default().text = Arc::from(text);
        }
        self.note_revision = self.note_revision.wrapping_add(1);
    }

    pub fn note_anchors(&self) -> impl DoubleEndedIterator<Item = (CommandBlockId, usize)> + '_ {
        // Terminal command ids are ordered by start row, including after reflow.
        self.notes
            .iter()
            .filter_map(|(&id, note)| Some((id, note.line?)))
    }

    pub fn note_entries(&self, query: &str) -> Arc<[CommandNoteEntry]> {
        let query = query.trim().to_lowercase();
        self.notes
            .iter()
            .filter_map(|(&id, note)| {
                if !query.is_empty()
                    && !note.text.to_lowercase().contains(&query)
                    && !note.preview.to_lowercase().contains(&query)
                {
                    return None;
                }
                Some(CommandNoteEntry {
                    id,
                    line: note.line?,
                    note: note.text.clone(),
                    preview: note.preview.clone(),
                    output_lines: note.output_lines,
                    complete: note.complete,
                    collapsed: self.collapsed.contains(&id),
                })
            })
            .collect()
    }

    pub fn matching_notes(&self, pattern: &regex::Regex) -> impl Iterator<Item = CommandBlockId> {
        self.notes.iter().filter_map(|(&id, note)| {
            (note.line.is_some() && pattern.is_match(&note.text)).then_some(id)
        })
    }

    /// A block already uses retained-grid coordinates. Only the snapshot's text
    /// needs conversion to a local viewport row.
    pub fn observe_tracked_snapshot(&mut self, snapshot: &TerminalSnapshot) {
        for (&id, note) in &mut self.notes {
            if let Ok(index) = snapshot
                .command_blocks
                .binary_search_by_key(&id, |block| block.id)
                && note.observe(&snapshot.command_blocks[index], snapshot)
            {
                self.note_revision = self.note_revision.wrapping_add(1);
            }
        }
    }

    pub fn sync_snapshot(&mut self, snapshot: &TerminalSnapshot) {
        if self.notes.is_empty() && self.collapsed.is_empty() && self.selected.is_none() {
            return;
        }
        self.observe_tracked_snapshot(snapshot);
        self.retain(&snapshot.command_blocks);
    }

    pub fn known_start(&self, id: CommandBlockId) -> Option<usize> {
        self.notes.get(&id)?.line
    }

    pub fn expand_all(&mut self) -> bool {
        let changed = !self.collapsed.is_empty();
        if changed && !self.notes.is_empty() {
            self.note_revision = self.note_revision.wrapping_add(1);
        }
        self.collapsed.clear();
        self.collapsed_revisions.clear();
        changed
    }

    pub fn retain(&mut self, blocks: &[CommandBlock]) {
        let retained =
            |id: &CommandBlockId| blocks.binary_search_by_key(id, |block| block.id).is_ok();
        let previous_count = self.collapsed.len();
        self.collapsed.retain(|id| {
            blocks
                .binary_search_by_key(id, |block| block.id)
                .ok()
                .map(|index| &blocks[index])
                .is_some_and(|block| {
                    block.complete
                        && !block.output.is_empty()
                        && self.collapsed_revisions.get(id).copied().unwrap_or(0)
                            == block.collapse_revision
                })
        });
        if previous_count != self.collapsed.len() && !self.notes.is_empty() {
            self.note_revision = self.note_revision.wrapping_add(1);
        }
        self.collapsed_revisions
            .retain(|id, _| self.collapsed.contains(id));
        if self.selected.is_some_and(|id| !retained(&id)) {
            self.selected = None;
        }
    }

    pub fn apply(
        &mut self,
        action: CommandBlockAction,
        blocks: &[CommandBlock],
        cursor: usize,
    ) -> bool {
        let (CommandBlockAction::Select(id) | CommandBlockAction::Toggle(id)) = action;
        let Some(block) = blocks
            .binary_search_by_key(&id, |block| block.id)
            .ok()
            .map(|index| &blocks[index])
        else {
            return false;
        };
        self.selected = Some(id);
        if matches!(action, CommandBlockAction::Toggle(_)) && block.can_collapse(cursor) {
            if self.notes.contains_key(&id) {
                self.note_revision = self.note_revision.wrapping_add(1);
            }
            if !self.collapsed.remove(&id) {
                self.collapsed.insert(id);
                self.collapsed_revisions.insert(id, block.collapse_revision);
            } else {
                self.collapsed_revisions.remove(&id);
            }
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{CommandBlockAction, TerminalCommandBlockState};
    use zzclawterm_terminal::TerminalScreen;

    #[test]
    fn revoked_and_reclosed_regions_discard_stale_fold_requests() {
        use zzclawterm_core::terminal::input_tracker::TerminalInputState;
        use zzclawterm_terminal::command_navigation::command_submission_evidence;
        let mut screen = TerminalScreen::new(80, 8);
        screen.advance(b"$ echo hi");
        let evidence =
            command_submission_evidence(&screen.snapshot(), &TerminalInputState::new(), b"\r")
                .unwrap();
        screen.note_command_submission(evidence);
        screen.advance(b"\r\nhi\r\n$ ");
        let blocks = screen.snapshot().command_blocks;
        let id = blocks[0].id;
        let mut state = TerminalCommandBlockState::default();
        assert!(state.apply(CommandBlockAction::Toggle(id), &blocks, 2));
        // Coalescing may hide the intermediate reopened frame from desktop.
        screen.advance(b"\r\nlate output\r\n$ ");
        state.retain(&screen.snapshot().command_blocks);
        assert!(!state.collapsed.contains(&id));
        assert_eq!(state.selected, Some(id));
        assert!(state.apply(
            CommandBlockAction::Toggle(id),
            &screen.snapshot().command_blocks,
            4
        ));
        state.retain(&screen.snapshot().command_blocks);
        assert!(state.collapsed.contains(&id));
    }

    #[test]
    fn expanding_late_command_snapshots_preserves_text_and_no_wrap_metadata() {
        use super::expanded_command_snapshot;
        use std::sync::Arc;
        for no_wrap in [false, true] {
            let mut screen = TerminalScreen::new(20, 8);
            screen.set_logical_line_snapshots(no_wrap);
            screen.advance(b"$ \x1b]133;B\x07run\r\n\x1b]133;C\x07one\r\ntwo\r\n\x1b]133;D;0\x07\x1b]133;A\x07$ ");
            let snapshot = screen.snapshot();
            let id = snapshot.command_blocks[0].id;
            screen.set_collapsed_commands([id].into());
            let folded = Arc::new(screen.viewport_snapshot(0));
            assert!(folded.display_rows.as_ref().unwrap().has_folds());
            let expanded = expanded_command_snapshot(folded.clone());
            assert!(expanded.display_rows.is_none());
            assert_eq!(expanded.rows(), folded.rows());
            assert_eq!(expanded.logical_lines.is_some(), no_wrap);
            assert!(Arc::ptr_eq(
                &expanded,
                &expanded_command_snapshot(expanded.clone())
            ));
            assert!(folded.display_rows.as_ref().unwrap().has_folds());
        }
    }

    #[test]
    fn selection_is_exclusive_and_running_blocks_do_not_collapse() {
        let mut screen = TerminalScreen::new(20, 8);
        screen.advance(b"$ \x1b]133;B\x07first\r\n\x1b]133;C\x07out\r\n\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07second");
        let snapshot = screen.snapshot();
        let first = snapshot.command_blocks[0].id;
        let second = snapshot.command_blocks[1].id;
        let mut state = TerminalCommandBlockState::default();
        assert!(state.apply(
            CommandBlockAction::Toggle(first),
            &snapshot.command_blocks,
            2
        ));
        assert_eq!(state.selected, Some(first));
        assert!(state.collapsed.contains(&first));
        assert!(!state.apply(
            CommandBlockAction::Toggle(second),
            &snapshot.command_blocks,
            2
        ));
        assert_eq!(state.selected, Some(second));
        assert!(!state.collapsed.contains(&second));
        assert!(state.apply(
            CommandBlockAction::Toggle(first),
            &snapshot.command_blocks,
            2
        ));
        assert!(state.collapsed.is_empty());
        state.retain(&[]);
        assert_eq!(state, TerminalCommandBlockState::default());
    }

    #[test]
    fn notes_follow_observed_command_blocks_and_empty_text_removes_them() {
        let mut screen = TerminalScreen::new(20, 8);
        screen.advance(
            b"$ \x1b]133;B\x07run\r\n\x1b]133;C\x07output\r\n\x1b]133;D;0\x07\x1b]133;A\x07$ ",
        );
        let snapshot = screen.snapshot();
        let id = snapshot.command_blocks[0].id;
        let mut state = TerminalCommandBlockState::default();
        state.set_note(id, "  release check  ");
        state.sync_snapshot(&snapshot);
        let pattern = regex::Regex::new("release").unwrap();
        assert_eq!(state.matching_notes(&pattern).collect::<Vec<_>>(), vec![id]);
        assert_eq!(
            state.known_start(id),
            Some(snapshot.command_blocks[0].rows.start)
        );
        assert!(state.apply(CommandBlockAction::Toggle(id), &snapshot.command_blocks, 2));
        state.expand_all();
        screen.resize(6, 8);
        let resized = screen.snapshot();
        state.sync_snapshot(&resized);
        assert_eq!(state.note(id), Some("release check"));
        assert_eq!(state.matching_notes(&pattern).next(), Some(id));
        state.set_note(id, "   ");
        assert!(state.note(id).is_none());
        state.set_note(id, "another release");
        state.retain(&[]);
        assert_eq!(state.note(id), Some("another release"));
        assert_eq!(state.matching_notes(&pattern).next(), None);
    }

    #[test]
    fn a_scrollback_frame_fills_the_preview_without_reindexing_unchanged_commands() {
        let mut screen = TerminalScreen::new(40, 6);
        screen.advance(&b"earlier\r\n".repeat(10));
        screen.advance(b"$ \x1b]133;B\x07docker ps\r\n\x1b]133;C\x07a\r\nb\r\n\x1b]133;D;0\x07\x1b]133;A\x07$ ");
        let earlier = screen.viewport_snapshot(0);
        let id = earlier.command_blocks[0].id;
        screen.advance(&b"later\r\n".repeat(50));
        let current = screen.viewport_snapshot(0);
        let mut state = TerminalCommandBlockState::default();
        state.set_note(id, "Production");
        state.sync_snapshot(&current);
        assert!(state.note_entries("docker").is_empty());
        assert_eq!(state.note_entries("production").len(), 1);
        state.observe_tracked_snapshot(&earlier);
        let revision = state.note_revision();
        state.sync_snapshot(&current);
        assert_eq!(state.note_revision(), revision);
        let entries = state.note_entries("  DOCKER ");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].line, 10);
        assert!(entries[0].preview.contains("docker ps"));
        assert!(state.apply(
            CommandBlockAction::Toggle(id),
            &current.command_blocks,
            current.total_rows - 1
        ));
        assert_ne!(state.note_revision(), revision);
        assert!(state.note_entries("docker")[0].collapsed);
        state.set_note(id, "Staging");
        assert!(state.note_entries("production").is_empty());
        assert_eq!(state.note_entries("docker")[0].note.as_ref(), "Staging");
        state.set_note(id, "");
        assert!(state.note_entries("").is_empty());
        assert!(state.known_start(id).is_none());
    }

    #[test]
    fn notes_remain_searchable_after_their_block_leaves_the_viewport() {
        let mut screen = TerminalScreen::new(20, 5);
        screen.advance(
            b"$ \x1b]133;B\x07old\r\n\x1b]133;C\x07old output\r\n\x1b]133;D;0\x07\x1b]133;A\x07$ ",
        );
        let first = screen.snapshot();
        let id = first.command_blocks[0].id;
        let mut state = TerminalCommandBlockState::default();
        state.set_note(id, "keep me");
        state.sync_snapshot(&first);
        screen.advance(b"\r\n");
        screen.advance(&b"history\r\n".repeat(20));
        screen.advance(b"$ ");
        let current = screen.viewport_snapshot(0);
        state.sync_snapshot(&current);
        // Retaining the current frame must keep note anchors even when the
        // command block is no longer present in that frame.
        state.retain(&[]);
        let pattern = regex::Regex::new("keep").unwrap();
        assert_eq!(state.matching_notes(&pattern).collect::<Vec<_>>(), vec![id]);
        assert_eq!(
            state.known_start(id),
            Some(first.command_blocks[0].rows.start)
        );
    }
}
