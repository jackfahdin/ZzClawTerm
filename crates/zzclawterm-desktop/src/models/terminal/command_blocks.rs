use std::collections::{BTreeMap, BTreeSet};
use zzclawterm_terminal::TerminalSnapshot;
use zzclawterm_terminal::command_blocks::{CommandBlock, CommandBlockId};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TerminalCommandBlockState {
    pub selected: Option<CommandBlockId>,
    pub collapsed: BTreeSet<CommandBlockId>,
    /// Session-local annotations keyed by the stable command-block identity.
    notes: BTreeMap<CommandBlockId, String>,
    // Absolute row anchors survive viewport-only changes until the next observation.
    known_starts: BTreeMap<CommandBlockId, usize>,
    /// Validation tags for requested folds, owned by this presentation state.
    collapsed_revisions: BTreeMap<CommandBlockId, u64>,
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
        self.notes.get(&id).map(String::as_str)
    }

    pub fn set_note(&mut self, id: CommandBlockId, note: &str) {
        let note = note.trim();
        if note.is_empty() {
            self.notes.remove(&id);
            self.known_starts.remove(&id);
        } else {
            self.notes.insert(id, note.to_owned());
        }
    }

    pub fn note_anchors(&self) -> impl DoubleEndedIterator<Item = (CommandBlockId, usize)> + '_ {
        // Terminal command ids are ordered by start row, including after reflow.
        self.known_starts.iter().map(|(&id, &line)| (id, line))
    }

    pub fn matching_notes(&self, pattern: &regex::Regex) -> impl Iterator<Item = CommandBlockId> {
        self.notes.iter().filter_map(|(&id, note)| {
            (self.known_starts.contains_key(&id) && pattern.is_match(note)).then_some(id)
        })
    }

    /// A block already uses retained-grid coordinates. Only the snapshot's text
    /// needs conversion to a local viewport row.
    pub fn observe_tracked_snapshot(&mut self, snapshot: &TerminalSnapshot) {
        for &id in self.notes.keys() {
            if let Ok(index) = snapshot
                .command_blocks
                .binary_search_by_key(&id, |block| block.id)
            {
                self.known_starts
                    .insert(id, snapshot.command_blocks[index].rows.start);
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
        self.known_starts.get(&id).copied()
    }

    pub fn expand_all(&mut self) -> bool {
        let changed = !self.collapsed.is_empty();
        self.collapsed.clear();
        self.collapsed_revisions.clear();
        changed
    }

    pub fn retain(&mut self, blocks: &[CommandBlock]) {
        let retained =
            |id: &CommandBlockId| blocks.binary_search_by_key(id, |block| block.id).is_ok();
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
