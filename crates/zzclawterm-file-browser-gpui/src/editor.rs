use gpui::{App, Entity, IntoElement, Window, div, prelude::*, px};
use zzclawterm_ui::{ZzClawDocumentEditor, ZzClawDocumentEditorState};
pub fn editor_surface(
    document: &Entity<ZzClawDocumentEditorState>,
    font: gpui::Font,
    font_size: f32,
    on_save: impl Fn(&mut Window, &mut App) + 'static,
) -> gpui::AnyElement {
    div()
        .size_full()
        .min_h_0()
        .min_w_0()
        .font(font)
        .text_size(px(font_size))
        .on_key_down(move |event, window, cx| {
            let modifiers = event.keystroke.modifiers;
            if (modifiers.platform || modifiers.control) && event.keystroke.key == "s" {
                on_save(window, cx);
                cx.stop_propagation();
            }
        })
        .child(ZzClawDocumentEditor::new(document))
        .into_any_element()
}
