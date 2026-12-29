use super::super::state::CommandSuggestionItem;
use crate::theme::ThemePalette;
use gpui::{FontWeight, SharedString, StyledText, TextRun, Window, rgb};
use rust_i18n::t;
use zzclawterm_core::completion::types::CompletionMode;
use zzclawterm_ui::sizing::UiMetrics;
use zzclawterm_ui::typography::{TerminalTypography, UI_CAPTION_REMS, resolve_rems};

/// Measure the same runs we paint, including highlighted matches and font fallbacks.
pub(super) struct CommandRow {
    pub label: StyledText,
    pub detail: SharedString,
    pub multiline: bool,
    pub is_history: bool,
    command_width: f32,
    detail_width: f32,
    gap: f32,
    shortened: bool,
}

impl CommandRow {
    pub fn measure(
        item: &CommandSuggestionItem,
        mode: CompletionMode,
        terminal: &TerminalTypography,
        metrics: UiMetrics,
        palette: ThemePalette,
        window: &Window,
    ) -> Self {
        let display = if item.display.trim().is_empty() {
            &item.command
        } else {
            &item.display
        };
        let multiline = item.command.contains(['\r', '\n']);
        let is_history = matches!(item.source.as_str(), "history" | "legacyHistory");
        // Bound shaping work for pasted scripts. GPUI handles the actual pixel ellipsis.
        let line = display.split(['\r', '\n']).next().unwrap_or_default();
        let label: SharedString = match line.char_indices().nth(256) {
            Some((end, _)) => format!("{}…", &line[..end]).into(),
            None => line.to_owned().into(),
        };
        // A token or shortcut can have a short label but expand to a long command.
        let shortened = multiline
            || label.as_ref() != display.as_str()
            || (display != &item.command && item.command.chars().nth(48).is_some());
        let runs = label_runs(&label, &item.indices, terminal, palette, window);
        let width = window
            .text_system()
            .layout_line(label.clone(), terminal.size, &runs, None)
            .width;
        // Outer border, selection stripe, horizontal padding, source icon and gaps.
        let gap = f32::from(window.rem_size()) / 2.;
        let mut command_width = f32::from(width.ceil()) + 2. + 2. + 3. * gap + 13.;
        if is_history {
            command_width += gap + metrics.text_height(20., 1);
        }
        let detail: SharedString = if multiline {
            t!("suggestions.openPasteReview").to_string().into()
        } else if mode == CompletionMode::Token {
            item.description
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(256)
                .collect::<String>()
                .into()
        } else {
            SharedString::default()
        };
        let detail_width = if detail.is_empty() {
            0.
        } else {
            let run = window.text_style().to_run(detail.len());
            let width = window
                .text_system()
                .layout_line(
                    detail.clone(),
                    resolve_rems(UI_CAPTION_REMS, window),
                    &[run],
                    None,
                )
                .width;
            f32::from(width.ceil()).min(metrics.menu_default_width(180.))
        };
        Self {
            label: StyledText::new(label).with_runs(runs),
            detail,
            multiline,
            is_history,
            command_width,
            detail_width,
            gap,
            shortened,
        }
    }

    pub fn preferred_width(&self) -> f32 {
        if self.detail_width > 0. {
            self.command_width + self.gap + self.detail_width
        } else {
            self.command_width
        }
    }

    pub fn clipped(&self, width: f32) -> bool {
        self.shortened || self.command_width > width
    }

    pub fn detail_width(&self, width: f32) -> f32 {
        let available = width - self.command_width - self.gap;
        if available < self.detail_width.min(3. * self.gap) {
            0.
        } else {
            available.min(self.detail_width)
        }
    }
}

fn label_runs(
    label: &str,
    indices: &[u32],
    terminal: &TerminalTypography,
    palette: ThemePalette,
    window: &Window,
) -> Vec<TextRun> {
    // Completion indices count Unicode scalars; GPUI run lengths count UTF-8 bytes.
    let mut runs: Vec<TextRun> = Vec::new();
    let mut previous = None;
    for (index, ch) in label.chars().enumerate() {
        let matched = indices.binary_search(&(index as u32)).is_ok();
        if previous == Some(matched)
            && let Some(run) = runs.last_mut()
        {
            run.len += ch.len_utf8();
            continue;
        }
        let mut run = window.text_style().to_run(ch.len_utf8());
        run.font = terminal.font.clone();
        run.color = rgb(if matched { palette.link } else { palette.text }).into();
        if matched {
            run.font.weight = FontWeight::SEMIBOLD;
        }
        runs.push(run);
        previous = Some(matched);
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::{CommandRow, CommandSuggestionItem};
    use gpui::{TestAppContext, div, point, prelude::*, px, size};
    use zzclawterm_core::completion::types::CompletionMode;
    use zzclawterm_ui::typography::{TerminalText as _, TerminalTypography};

    #[test]
    fn highlighted_unicode_label_uses_available_pixels_instead_of_a_byte_limit() {
        let mut cx = TestAppContext::single();
        let window = cx.add_empty_window();
        let command = "cd 项目目录/终端工具/测试数据/中文文件夹";
        let item = CommandSuggestionItem {
            display: command.into(),
            command: command.into(),
            source: "static".into(),
            indices: vec![0, 1, 3, 4, 18],
            description: "切换目录".into(),
            fillable: true,
            score: 1,
        };
        for width in [480., 120.] {
            let row = window.update(|window, cx| {
                CommandRow::measure(
                    &item,
                    CompletionMode::Token,
                    &TerminalTypography::current(cx),
                    Default::default(),
                    zzclawterm_ui::theme_palette("github-dark"),
                    window,
                )
            });
            let layout = row.label.layout().clone();
            let detail = row.detail_width(width);
            window.draw(point(px(0.), px(0.)), size(px(width), px(40.)), |_, cx| {
                div().w_full().terminal_text(cx).truncate().child(row.label)
            });
            if width == 480. {
                assert_eq!(layout.text(), command);
                assert!(detail > 0.);
            } else {
                assert!(layout.text().ends_with('…'));
                assert_eq!(detail, 0.);
            }
        }
    }
}
