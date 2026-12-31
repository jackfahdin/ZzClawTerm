use gpui::{IntoElement, RenderOnce};

use crate::text::{ZzClawCodeHighlights, ZzClawTextState, ZzClawTextStyle};

/// Selectable code whose syntax has already been parsed by a background job.
#[derive(IntoElement)]
pub struct ZzClawSelectableCode {
    state: ZzClawTextState,
    style: ZzClawTextStyle,
    highlights: ZzClawCodeHighlights,
    max_lines: Option<usize>,
}

impl ZzClawSelectableCode {
    pub fn from_state(
        state: &ZzClawTextState,
        style: ZzClawTextStyle,
        highlights: ZzClawCodeHighlights,
    ) -> Self {
        Self {
            state: state.clone(),
            style,
            highlights,
            max_lines: None,
        }
    }

    /// Limit the painted preview by wrapped visual lines, retaining the full source.
    pub fn max_lines(mut self, max_lines: usize) -> Self {
        self.max_lines = Some(max_lines);
        self
    }
}

impl RenderOnce for ZzClawSelectableCode {
    fn render(self, window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let style = self.style.raw_code(window).terminal_code_block(cx);
        self.state.set_code_highlights(self.highlights);
        let mut view = style.apply(self.state.view());
        if let Some(max_lines) = self.max_lines {
            view = view.max_lines(max_lines);
        }
        self.state.present(view, style, window, cx)
    }
}
