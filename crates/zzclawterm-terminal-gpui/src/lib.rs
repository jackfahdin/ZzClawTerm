//! GPUI terminal painting helpers (element + line rendering).

use std::sync::OnceLock;

use gpui::{FontFeatureTag, FontFeatures};

pub mod command_blocks;
pub mod decorations;
pub mod ime;
pub mod scrollbar;
pub mod selection;
mod types;
pub mod wheel_zoom;

mod ansi;
mod contrast;
mod element;
pub mod fonts;
pub mod geometry;
mod glyphs;
pub mod gutter;
mod images;
mod input;
pub mod keywords;
mod paint;
mod paint_mask;
pub mod render_cache;
mod semantic;
mod semantic_roles;

static TERMINAL_FONT_FEATURES: OnceLock<FontFeatures> = OnceLock::new();

/// Returns the OpenType feature set used by the fixed-width terminal.
///
/// Terminal columns are determined by a character grid, so shaping must disable
/// features that merge characters or otherwise change glyph count during both
/// measurement and painting.
pub fn terminal_font_features() -> FontFeatures {
    TERMINAL_FONT_FEATURES
        .get_or_init(|| {
            FontFeatures::new([
                (FontFeatureTag::CALT, 0),
                (FontFeatureTag::expect_valid(*b"clig"), 0),
                (FontFeatureTag::expect_valid(*b"liga"), 0),
            ])
        })
        .clone()
}

/// Colors supplied by the device are independent from user highlights and
/// selection colors. Apply this policy without changing the terminal snapshot.
#[derive(Clone, Copy, Default, Hash)]
struct TerminalColors {
    bold_default_foreground: bool,
    ignore_ansi: bool,
}

impl TerminalColors {
    fn style(self, mut style: zzclawterm_terminal::CellStyle) -> zzclawterm_terminal::CellStyle {
        if self.ignore_ansi {
            style.fg = None;
            style.fg_rgb = None;
            style.bg = None;
            style.bg_rgb = None;
            style.reverse = false;
        }
        style
    }

    fn brighten_bold(self) -> bool {
        self.bold_default_foreground && !self.ignore_ansi
    }
}

fn resolve_cell_fg(
    palette: zzclawterm_ui::ThemePalette,
    style: zzclawterm_terminal::CellStyle,
    bold_default_foreground: bool,
) -> u32 {
    if style.reverse {
        if let Some(rgb) = style.bg_rgb {
            return rgb;
        }
        return style
            .bg
            .map(|index| palette.terminal_ansi_color(index))
            .unwrap_or(palette.terminal_bg);
    }
    if let Some(rgb) = style.fg_rgb {
        return rgb;
    }
    match style.fg {
        Some(index) if style.bold && index < 8 => palette.terminal_ansi_color(index + 8),
        Some(index) => palette.terminal_ansi_color(index),
        None if style.bold && bold_default_foreground => {
            palette.terminal_fg_intense.unwrap_or(palette.terminal_fg)
        }
        None => palette.terminal_fg,
    }
}

fn resolve_cell_bg(
    palette: zzclawterm_ui::ThemePalette,
    style: zzclawterm_terminal::CellStyle,
    bold_default_foreground: bool,
) -> Option<u32> {
    if style.reverse {
        // Resolve bold on the source foreground, including the user's default
        // foreground setting, before moving that color to the background.
        return Some(resolve_cell_fg(
            palette,
            zzclawterm_terminal::CellStyle {
                reverse: false,
                ..style
            },
            bold_default_foreground,
        ));
    }
    style
        .bg_rgb
        .or_else(|| style.bg.map(|index| palette.terminal_ansi_color(index)))
}

pub use element::{
    TerminalBufferMatch, TerminalGridSelection, TerminalLineDecorations, TerminalSearchFlags,
    ZzClawTerminalElement, ZzClawTerminalLayoutCache, ZzClawTerminalLayoutCacheStats,
};
pub use input::{
    TerminalKeyMode, initial_terminal_screen, macos_terminal_key_down, terminal_key_bytes,
    terminal_key_bytes_with_mode, terminal_key_release_bytes_with_mode,
    terminal_screen_from_output, trim_terminal_output,
};
pub use keywords::terminal_buffer_matches;
pub use keywords::{
    TerminalKeywordHighlightConfig, TerminalKeywordHighlightPrecomputeStats,
    TerminalKeywordHighlightSnapshot, TerminalKeywordHighlighter,
    compile_terminal_keyword_highlighter, precompute_terminal_keyword_highlights,
    precompute_terminal_keyword_highlights_for_rows,
    precompute_terminal_keyword_highlights_for_rows_with_stats,
    precompute_terminal_keyword_highlights_for_rows_with_stats_and_cancel,
    terminal_keyword_highlight_config_key, terminal_keyword_highlight_expanded_rows,
    terminal_keyword_rules_key,
};

#[cfg(test)]
mod tests;

pub mod stripes;
pub mod unwrapped;
