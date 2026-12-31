use gpui::{
    Context, FontWeight, IntoElement, KeyDownEvent, MouseButton, SharedString, div, prelude::*, px,
    rgb, rgba, svg, uniform_list,
};
use rust_i18n::t;
use zzclawterm_ui::{ZzClawIconButton, ZzClawScrollable as _, ZzClawSearchInput, ZzClawTooltip};

use super::NOTES_QUERY;
use crate::features::{ZzClawTermApp, text_inputs::TextInputSetup};

const PANEL_WIDTH: f32 = 300.;
const RIGHT_INSET: f32 = 22.;
const COMMAND_NOTES_ROW_HEIGHT: f32 = 48.;
const MAX_VISIBLE_ROWS: usize = 5;

impl ZzClawTermApp {
    fn command_note_mouse_up(
        &mut self,
        _: &gpui::MouseUpEvent,
        _: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        // A release at the window root can copy an existing terminal selection.
        // Allow drags that began outside the overlay to finish normally.
        if !self.terminal.selection.dragging && self.terminal.view.scrollbar_drag.is_none() {
            cx.stop_propagation();
        }
    }

    pub(in crate::features::terminal) fn command_notes_trigger(
        &self,
        count: usize,
        top: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let palette = self.theme_palette();
        let tooltip = t!("terminalCommandNotes.open").to_string();
        div()
            .id("terminal-command-notes-trigger")
            .debug_selector(|| "terminal-command-notes-trigger".into())
            .absolute()
            .top(px(top))
            .right(px(RIGHT_INSET))
            .h(px(22.))
            .px_2()
            .rounded_md()
            .border_1()
            .border_color(rgba((palette.border << 8) | 0xc8))
            .bg(rgba((palette.surface << 8) | 0xe6))
            .shadow_sm()
            .occlude()
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_1()
            .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(palette.text_muted))
            .hover(|style| {
                style
                    .bg(rgb(palette.hover))
                    .border_color(rgb(palette.primary))
                    .text_color(rgb(palette.text))
            })
            .tooltip(move |window, cx| ZzClawTooltip::new(tooltip.clone()).build(window, cx))
            .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, cx.listener(Self::command_note_mouse_up))
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|app, _, window, cx| {
                cx.stop_propagation();
                app.toggle_terminal_command_notes_panel(window, cx);
            }))
            .child(
                svg()
                    .size(px(12.))
                    .flex_none()
                    .path("icons/notes.svg")
                    .text_color(rgb(palette.primary)),
            )
            .child(count.to_string())
    }

    pub(in crate::features::terminal) fn command_notes_overlay(
        &mut self,
        top: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let palette = self.theme_palette();
        let mut command_font = self.gpui_terminal_font().font();
        command_font.weight = FontWeight(self.settings.summary().terminal_font_weight as f32);
        let panel = self
            .terminal
            .command_notes_panel
            .as_mut()
            .expect("open notes panel");
        let session_id = panel.session_id.clone();
        let blocks = &self.terminal.view.views[&session_id].command_blocks;
        panel.refresh(blocks);
        let total = blocks.note_count();
        let selected = panel.selected;
        let entries = panel.entries.clone();
        let scroll = panel.scroll.clone();
        let focus = panel.focus.clone();
        let query = panel.query.clone();
        let row_count = entries.len();
        let count_label = if row_count == total {
            total.to_string()
        } else {
            format!("{row_count}/{total}")
        };
        let list_height = if row_count == 0 {
            56.
        } else {
            row_count.min(MAX_VISIBLE_ROWS) as f32 * COMMAND_NOTES_ROW_HEIGHT + 8.
        };
        let search = (total != 0 || !query.is_empty()).then(|| {
            self.text_input(
                NOTES_QUERY,
                &query,
                TextInputSetup::placeholder(t!("terminalCommandNotes.searchPlaceholder")),
                cx,
            )
        });
        let app = cx.weak_entity();
        let rows = uniform_list(
            "terminal-command-notes-rows",
            row_count,
            move |range, _, _| {
                let edit_tooltip = t!("terminalCommandNoteEdit").to_string();
                let delete_tooltip = t!("terminalCommandNotes.delete").to_string();
                let output_lines_label = t!("terminalCommandNotes.outputLines").to_string();
                range
                    .map(|index| {
                        let entry = &entries[index];
                        let id = entry.id;
                        let jump_app = app.clone();
                        let edit_app = app.clone();
                        let delete_app = app.clone();
                        let edit_session_id = session_id.clone();
                        let is_selected = selected == Some(id);
                        let note = entry.note.to_string();
                        let note_tooltip = note.clone();
                        let command = if entry.preview.is_empty() {
                            format!("#{}", entry.line + 1)
                        } else {
                            entry.preview.to_string()
                        };
                        let output_lines = entry.output_lines;
                        let status_badge = if entry.collapsed {
                            Some((t!("terminalCommandNotes.collapsed"), palette.text_muted))
                        } else if !entry.complete {
                            Some((t!("terminalCommandNotes.running"), palette.primary))
                        } else {
                            None
                        };
                        let row_group =
                            SharedString::from(format!("terminal-command-note-group-{id:?}"));
                        let edit_tooltip = edit_tooltip.clone();
                        let delete_tooltip = delete_tooltip.clone();
                        div()
                            .id(SharedString::from(format!(
                                "terminal-command-note-row-{id:?}"
                            )))
                            .debug_selector(move || {
                                format!("terminal-command-note-row-idx-{index}")
                            })
                            .group(row_group.clone())
                            .relative()
                            .w_full()
                            .h(px(COMMAND_NOTES_ROW_HEIGHT))
                            .pl(px(10.))
                            .pr_2()
                            .py(px(5.))
                            .rounded_sm()
                            .bg(if is_selected {
                                rgb(palette.hover)
                            } else {
                                rgba(0x00000000)
                            })
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(palette.hover)))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .gap(px(2.))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                let _ = jump_app
                                    .update(cx, |app, cx| app.activate_command_note(Some(id), cx));
                            })
                            .when(is_selected, |this| {
                                this.child(
                                    div()
                                        .absolute()
                                        .left(px(2.))
                                        .top(px(7.))
                                        .bottom(px(7.))
                                        .w(px(2.))
                                        .rounded_full()
                                        .bg(rgb(palette.primary)),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "terminal-command-note-title-{id:?}"
                                            )))
                                            .min_w_0()
                                            .flex_1()
                                            .text_size(zzclawterm_ui::typography::UI_COMPACT_REMS)
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(palette.text))
                                            .truncate()
                                            .tooltip(move |window, cx| {
                                                ZzClawTooltip::new(note_tooltip.clone())
                                                    .build(window, cx)
                                            })
                                            .child(note),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .flex()
                                            .items_center()
                                            .gap(px(2.))
                                            .opacity(if is_selected { 0.85 } else { 0.45 })
                                            .group_hover(row_group, |style| style.opacity(1.0))
                                            .child(
                                                ZzClawIconButton::new(
                                                    SharedString::from(format!(
                                                        "terminal-command-note-edit-{id:?}"
                                                    )),
                                                    "icons/edit.svg",
                                                )
                                                .size(px(20.))
                                                .icon_size(px(12.))
                                                .tooltip(edit_tooltip)
                                                .on_click(move |_, window, cx| {
                                                    cx.stop_propagation();
                                                    let edit_app = edit_app.clone();
                                                    let session_id = edit_session_id.clone();
                                                    let _ = edit_app.update(cx, |this, cx| {
                                                        this.edit_terminal_command_block_note(
                                                            &session_id,
                                                            id,
                                                            window,
                                                            cx,
                                                        );
                                                    });
                                                }),
                                            )
                                            .child(
                                                ZzClawIconButton::new(
                                                    SharedString::from(format!(
                                                        "terminal-command-note-delete-{id:?}"
                                                    )),
                                                    "icons/delete.svg",
                                                )
                                                .size(px(20.))
                                                .icon_size(px(12.))
                                                .tooltip(delete_tooltip)
                                                .on_click(move |_, window, cx| {
                                                    cx.stop_propagation();
                                                    let delete_app = delete_app.clone();
                                                    let _ = delete_app.update(cx, |app, cx| {
                                                        app.delete_command_note(id, window, cx);
                                                    });
                                                }),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .flex_1()
                                            .font(command_font.clone())
                                            .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
                                            .text_color(rgb(palette.text_dimmed))
                                            .truncate()
                                            .child(command),
                                    )
                                    .when(output_lines > 0, |this| {
                                        this.child(
                                            div()
                                                .flex_none()
                                                .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
                                                .text_color(rgb(palette.text_muted))
                                                .child(format!(
                                                    "{output_lines} {output_lines_label}"
                                                )),
                                        )
                                    })
                                    .when_some(status_badge, |this, (label, color)| {
                                        this.child(
                                            div()
                                                .flex_none()
                                                .px(px(4.))
                                                .py(px(1.))
                                                .rounded_sm()
                                                .bg(rgb(palette.surface_elevated))
                                                .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
                                                .text_color(rgb(color))
                                                .child(label),
                                        )
                                    }),
                            )
                            .into_any_element()
                    })
                    .collect()
            },
        )
        .size_full()
        .track_scroll(&scroll);

        let enter_app = cx.weak_entity();
        let esc_app = cx.weak_entity();

        let panel = div()
            .id("terminal-command-notes-panel")
            .debug_selector(|| "terminal-command-notes-panel".into())
            .w(px(PANEL_WIDTH))
            .max_w_full()
            .max_h_full()
            .rounded_md()
            .border_1()
            .border_color(rgb(palette.border))
            .bg(self.shell_surface_color(palette.surface))
            .shadow_lg()
            .occlude()
            .track_focus(&focus)
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, cx.listener(Self::command_note_mouse_up))
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(move |app, event: &KeyDownEvent, window, cx| {
                if !focus.is_focused(window) {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "escape" => app.close_command_notes_panel(window, cx),
                    "up" => app.move_command_note(false, cx),
                    "down" => app.move_command_note(true, cx),
                    "enter" => app.activate_command_note(None, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(
                div()
                    .flex_none()
                    .h(px(28.))
                    .px_2p5()
                    .border_b_1()
                    .border_color(rgb(palette.border))
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        svg()
                            .size(px(12.))
                            .flex_none()
                            .path("icons/notes.svg")
                            .text_color(rgb(palette.primary)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .text_size(zzclawterm_ui::typography::UI_CAPTION_REMS)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.text))
                            .truncate()
                            .child(t!("terminalCommandNotes.title")),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px(px(5.))
                            .py(px(1.))
                            .rounded_sm()
                            .bg(rgb(palette.surface_elevated))
                            .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
                            .text_color(rgb(palette.text_muted))
                            .child(count_label),
                    )
                    .child(
                        ZzClawIconButton::new(
                            "terminal-command-notes-close",
                            "icons/window/close.svg",
                        )
                        .size(px(20.))
                        .icon_size(px(11.))
                        .tooltip(t!("common.close").to_string())
                        .on_click(cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.close_command_notes_panel(window, cx);
                        })),
                    ),
            )
            .when_some(search, |this, search| {
                this.child(
                    div()
                        .flex_none()
                        .w_full()
                        .px_2()
                        .py_1p5()
                        .border_b_1()
                        .border_color(rgb(palette.border))
                        .child(
                            ZzClawSearchInput::new("terminal-command-notes-search", &search)
                                .compact()
                                .on_vertical_navigation(
                                    cx.listener(|app, down, _, cx| {
                                        app.move_command_note(*down, cx)
                                    }),
                                )
                                .on_plain_enter(move |_, cx| {
                                    let _ = enter_app
                                        .update(cx, |app, cx| app.activate_command_note(None, cx));
                                })
                                .on_escape(move |window, cx| {
                                    let _ = esc_app.update(cx, |app, cx| {
                                        app.close_command_notes_panel(window, cx)
                                    });
                                }),
                        ),
                )
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(list_height))
                    .min_h_0()
                    .p_1()
                    .overflow_hidden()
                    .when(row_count == 0, |this| {
                        this.flex()
                            .items_center()
                            .justify_center()
                            .px_3()
                            .text_size(zzclawterm_ui::typography::UI_CAPTION_REMS)
                            .text_color(rgb(palette.text_muted))
                            .child(if query.trim().is_empty() {
                                t!("terminalCommandNotes.empty")
                            } else {
                                t!("terminalCommandNotes.noMatches")
                            })
                    })
                    .when(row_count > 0, |this| {
                        this.child(rows).vertical_scrollbar(&scroll)
                    }),
            );
        // Constrain the panel to the inset canvas on narrow split panes.
        div()
            .absolute()
            .top(px(top))
            .right(px(RIGHT_INSET))
            .left(px(6.))
            .bottom(px(6.))
            .flex()
            .flex_col()
            .items_end()
            .child(panel)
    }
}
