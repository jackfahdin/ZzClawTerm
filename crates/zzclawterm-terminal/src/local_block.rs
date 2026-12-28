//! Local, plain-text output which must not consume or redraw the remote input line.
use crate::{TermSize, TerminalCore, ZzClawTermEventProxy, cell_text_is_blank};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::{Color, Handler};

const MAX_PENDING_BLOCKS: usize = 8;
const MAX_BLOCK_BYTES: usize = 256 * 1024;

impl TerminalCore {
    /// Insert a completed, independently executed job above the live prompt.
    /// Full-screen applications own their screen until the primary shell returns.
    pub fn insert_local_block(&mut self, text: String) -> bool {
        if text.is_empty() {
            return false;
        }
        // A full-screen program can defer display indefinitely. Bound allocations
        // as well as the number of pending jobs, including oversized string capacity.
        let text = if text.len() > MAX_BLOCK_BYTES {
            text[text.ceil_char_boundary(text.len() - MAX_BLOCK_BYTES)..].to_owned()
        } else if text.capacity() > MAX_BLOCK_BYTES {
            text.into_boxed_str().into_string()
        } else {
            text
        };
        if self.pending_local_blocks.len() == MAX_PENDING_BLOCKS {
            self.pending_local_blocks.pop_front();
        }
        self.pending_local_blocks.push_back(text);
        self.flush_local_blocks()
    }

    pub(super) fn flush_local_blocks(&mut self) -> bool {
        if !self.command_block_display_supported() || self.origin_mode() || self.cols < 2 {
            return false;
        }
        let cursor = self.term.grid().cursor.point.line.0 as usize;
        let state = &self.primary_lines;
        let mut start = state
            .active_input_start
            .or(state.pending_command_prompt)
            .map(|line| line.saturating_sub(state.logical_origin).max(0) as usize)
            .unwrap_or(cursor)
            .min(cursor);
        while start > 0
            && self.term.grid()[Line(start as i32 - 1)][Column(self.cols - 1)]
                .flags
                .contains(Flags::WRAPLINE)
        {
            start -= 1;
        }
        let room = (cursor + 1..self.rows)
            .rev()
            .take_while(|row| {
                let line = &self.term.grid()[Line(*row as i32)];
                (0..self.cols).all(|col| cell_text_is_blank(&line[Column(col)]))
            })
            .count();
        if start + room == 0 {
            return false;
        }
        // Render into a separate grid. Never run job text through the live
        // escape parser, shell integration, terminal replies or saved cursor.
        let mut block = Term::new(
            Config {
                scrolling_history: (262_144 / self.cols).min(2048),
                ..Config::default()
            },
            &TermSize {
                cols: self.cols,
                rows: 2,
            },
            ZzClawTermEventProxy::default(),
        );
        let mut first = true;
        for text in self.pending_local_blocks.drain(..) {
            // Local rows also participate in the ASCII fast path after insertion.
            self.grid_may_hold_wide_cells |= !text.is_ascii();
            for line in text.lines() {
                if !first {
                    block.carriage_return();
                    block.linefeed();
                }
                first = false;
                for ch in line.chars() {
                    if ch == '\t' {
                        block.put_tab(1);
                    } else if !ch.is_control() {
                        block.input(ch);
                    }
                }
            }
        }
        let mut from = block.topmost_line();
        let count = (block.grid().cursor.point.line.0 - from.0 + 1) as usize;
        let down = count.min(room);
        let before = start + down;
        let insertion = self.primary_lines.logical_origin + start as i64;
        let grid = self.term.grid_mut();
        let template = std::mem::take(&mut grid.cursor.template);
        if down > 0 {
            grid.scroll_down::<Color>(&(Line(start as i32)..Line(self.rows as i32)), down);
            grid.cursor.point.line += down;
        }
        // Only scroll the region above the input. This also keeps any wrapped
        // continuation after the caret intact, even for blocks taller than a page.
        let mut left = count;
        while left > 0 {
            let n = left.min(before);
            let scroll = n.saturating_sub(if left == count { down } else { 0 });
            if scroll > 0 {
                grid.scroll_up::<Color>(&(Line(0)..Line(before as i32)), scroll);
            }
            for row in before - n..before {
                std::mem::swap(&mut grid[Line(row as i32)], &mut block.grid_mut()[from]);
                from += 1;
            }
            left -= n;
        }
        grid.cursor.template = template;

        let shift = count as i64;
        let state = &mut self.primary_lines;
        let moved = state.metadata.split_off(&insertion);
        state
            .metadata
            .extend(moved.into_iter().map(|(line, meta)| (line + shift, meta)));
        for line in [
            &mut state.active_input_start,
            &mut state.active_input_end,
            &mut state.pending_command_prompt,
        ]
        .into_iter()
        .flatten()
        .filter(|line| **line >= insertion)
        {
            *line += shift;
        }
        if let Some(anchor) = &mut state.input_anchor
            && anchor.line_id.logical_line >= insertion
        {
            anchor.line_id.logical_line += shift;
        }
        for command in state
            .command_blocks
            .entries
            .iter_mut()
            .rev()
            .take_while(|c| c.start >= insertion)
        {
            command.start += shift;
            command.output = command.output.map(|line| line + shift);
            command.end = command.end.map(|line| line + shift);
        }
        self.reset_command_navigation();
        self.sync_presentation_state();
        self.clear_snapshot_row_cache();
        self.stamp_changed_lines();
        self.last_damage_summary.full = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::TerminalCore;

    #[test]
    fn inserted_block_preserves_typed_text_caret_anchor_and_remote_parser() {
        let mut term = TerminalCore::new(20, 7);
        term.advance(b"prior\r\n$ \x1b]133;B\x07draft\x1b[2D\x1b]2;partial");
        assert!(term.insert_local_block("AI:SSH\nresult".into()));
        let snapshot = term.snapshot();
        assert_eq!(snapshot.cursor.col, 5);
        assert_eq!(
            snapshot.line(snapshot.cursor.row).unwrap().trim_end(),
            "$ draft"
        );
        assert_eq!(snapshot.shell_input_anchor.unwrap().col, 2);
        assert_eq!(
            snapshot.shell_input_anchor.unwrap().line_id,
            snapshot.rows()[snapshot.cursor.row].line_id.unwrap()
        );
        term.advance(b" title\x07X");
        let text = term.all_text().unwrap();
        assert!(text.contains("prior\nAI:SSH\nresult\n$ draXt"));
        let effects = term.take_effects();
        assert_eq!(effects.title.as_deref(), Some("partial title"));
        assert!(effects.pty_write.is_empty());
    }

    #[test]
    fn large_block_precedes_wrapped_prompt_and_cannot_execute_controls() {
        let mut term = TerminalCore::new(10, 4);
        term.advance(b"a\r\nb\r\n$ abcdefghijk");
        assert!(term.insert_local_block("1\n2\n3\n4\n5\n6\n\x1b[2J7".into()));
        let text = term.all_text().unwrap();
        assert!(text.contains("a\nb\n1\n2\n3\n4\n5\n6\n[2J7\n$ abcdefgh"));
        let cursor = term.snapshot().cursor;
        assert_eq!((cursor.row, cursor.col), (3, 3));
        term.advance(b"X");
        assert!(term.all_text().unwrap().contains("ijkX"));
    }

    #[test]
    fn deferred_blocks_are_bounded_and_do_not_cross_reconnects() {
        let mut term = TerminalCore::new(30, 7);
        term.advance(b"\x1b[?1049h");
        for n in 0..10 {
            assert!(!term.insert_local_block(format!("result {n}")));
        }
        assert_eq!(term.pending_local_blocks.len(), 8);
        term.insert_local_block("中".repeat(100_000));
        let tail = term.pending_local_blocks.back().unwrap();
        assert!(tail.len() <= super::MAX_BLOCK_BYTES && tail.ends_with('中'));
        term.reset_session_input_protocols();
        term.advance(b"\x1b[?1049lnew session");
        assert_eq!(term.all_text().unwrap().trim(), "new session");
    }

    #[test]
    fn independent_output_waits_for_primary_screen() {
        let mut term = TerminalCore::new(30, 7);
        term.advance(b"$ typing\x1b[?1049hTUI");
        assert!(!term.insert_local_block("summary".into()));
        assert!(!term.all_text().unwrap().contains("summary"));
        term.advance(b"\x1b[?1049l");
        assert!(term.all_text().unwrap().contains("summary\n$ typing"));
    }
}
