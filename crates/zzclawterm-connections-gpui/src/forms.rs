use gpui::{
    AnyElement, FontWeight, IntoElement, SharedString, div, prelude::*, px, rgb, rgba, svg,
};
use std::borrow::Cow;
use zzclawterm_ui::typography::{
    UI_BODY_REMS, UI_CAPTION_LINE, UI_CAPTION_REMS, UI_WEIGHT_HEADING,
};
use zzclawterm_ui::{ThemePalette, ZZCLAW_FORM_CONTROL_HEIGHT_PX, ZzClawSelect, ZzClawSwitch};
pub const EDITOR_CONTROL_HEIGHT_PX: f32 = ZZCLAW_FORM_CONTROL_HEIGHT_PX;
/// A field's caption, and whether it carries the required marker.
#[derive(Clone, Default)]
pub struct FieldLabel {
    text: SharedString,
    required: bool,
}

impl FieldLabel {
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

impl From<&'static str> for FieldLabel {
    fn from(text: &'static str) -> Self {
        Self {
            text: SharedString::from(text),
            required: false,
        }
    }
}

impl From<String> for FieldLabel {
    fn from(text: String) -> Self {
        Self {
            text: SharedString::from(text),
            required: false,
        }
    }
}

impl<'a> From<Cow<'a, str>> for FieldLabel {
    fn from(text: Cow<'a, str>) -> Self {
        Self {
            text: SharedString::from(text),
            required: false,
        }
    }
}

impl From<SharedString> for FieldLabel {
    fn from(text: SharedString) -> Self {
        Self {
            text,
            required: false,
        }
    }
}

/// Mark a caption as required, so it renders with the red asterisk.
pub fn required(label: impl Into<FieldLabel>) -> FieldLabel {
    let mut label = label.into();
    label.required = true;
    label
}

/// The caption above an input or a select.
pub fn field_caption(palette: ThemePalette, label: &FieldLabel) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_0p5()
        .text_xs()
        .text_color(rgb(palette.text_muted))
        .child(label.text.clone())
        .when(label.required, |this| {
            this.child(div().text_color(rgb(palette.danger)).child("*"))
        })
}

pub fn connection_tree_indent_px(depth: usize) -> f32 {
    if depth == 0 {
        8.
    } else {
        8. + depth as f32 * 16. + 16.
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorCalloutTone {
    Info,
    Warning,
}

pub fn editor_callout(
    palette: ThemePalette,
    tone: EditorCalloutTone,
    text: impl Into<SharedString>,
) -> gpui::Div {
    let (tint, foreground) = match tone {
        EditorCalloutTone::Info => (palette.accent, palette.text_muted),
        EditorCalloutTone::Warning => (palette.warning, palette.warning),
    };
    div()
        .min_w_0()
        .rounded_md()
        .border_1()
        .border_color(rgba((tint << 8) | 0x66))
        .bg(rgba((tint << 8) | 0x14))
        .px_3()
        .py_2()
        .text_size(UI_CAPTION_REMS)
        .line_height(UI_CAPTION_LINE)
        .text_color(rgb(foreground))
        .child(text.into())
}

/// Keep group actions outside the card so they can wrap at narrow widths.
pub fn editor_section_group(
    palette: ThemePalette,
    title: Option<SharedString>,
    description: Option<SharedString>,
    action: Option<AnyElement>,
    content: impl IntoElement,
) -> gpui::Div {
    let mut group = div().min_w_0().flex_none().flex().flex_col().gap_2();
    if title.is_some() || description.is_some() || action.is_some() {
        let heading = div()
            .min_w_0()
            .flex_1()
            .flex()
            .flex_col()
            .gap_0p5()
            .when_some(title, |heading, title| {
                heading.child(
                    div()
                        .text_size(UI_BODY_REMS)
                        .font_weight(UI_WEIGHT_HEADING)
                        .text_color(rgb(palette.text))
                        .child(title),
                )
            })
            .when_some(description, |heading, description| {
                heading.child(
                    div()
                        .text_size(UI_CAPTION_REMS)
                        .line_height(UI_CAPTION_LINE)
                        .text_color(rgb(palette.text_muted))
                        .child(description),
                )
            });
        group = group.child(
            div()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(heading)
                .when_some(action, |header, action| {
                    header.child(div().min_w_0().max_w_full().child(action))
                }),
        );
    }
    group.child(
        div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_3()
            .rounded(px(8.))
            .border_1()
            .border_color(rgba(palette.card_border_rgba()))
            .bg(rgb(palette.surface))
            .px_4()
            .py_3()
            .child(content),
    )
}

/// Only visible rows get separators, including when optional rows are omitted.
#[derive(gpui::IntoElement)]
pub struct EditorRowList {
    palette: ThemePalette,
    rows: Vec<AnyElement>,
}

pub fn editor_row_list(palette: ThemePalette) -> EditorRowList {
    EditorRowList {
        palette,
        rows: Vec::new(),
    }
}

impl ParentElement for EditorRowList {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.rows.extend(elements);
    }
}

impl gpui::RenderOnce for EditorRowList {
    fn render(self, _: &mut gpui::Window, _: &mut gpui::App) -> impl IntoElement {
        let border = rgba(self.palette.divider_border_rgba());
        div()
            .min_w_0()
            .flex()
            .flex_col()
            .children(self.rows.into_iter().enumerate().map(|(index, element)| {
                div()
                    .min_w_0()
                    .when(index != 0, |row| row.border_t_1().border_color(border))
                    .child(element)
            }))
    }
}

#[allow(clippy::too_many_arguments)]
pub fn editor_toggle_row(
    palette: ThemePalette,
    id: &'static str,
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    warning: Option<SharedString>,
    checked: bool,
    enabled: bool,
    on_click: impl Fn(&bool, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Div {
    let label = label.into();
    let control = ZzClawSwitch::new(id)
        .checked(checked)
        .disabled(!enabled)
        .tooltip(label.clone())
        .on_click(move |value, window, cx| {
            if enabled {
                on_click(value, window, cx);
            }
        });
    editor_toggle_row_body(palette, label, description, warning, enabled, control)
}

#[inline(never)]
fn editor_toggle_row_body(
    palette: ThemePalette,
    label: SharedString,
    description: Option<SharedString>,
    warning: Option<SharedString>,
    enabled: bool,
    control: ZzClawSwitch,
) -> gpui::Div {
    let has_details = description.is_some() || warning.is_some();
    let mut text = div().min_w_0().flex_1().flex().flex_col().gap_0p5().child(
        div()
            .text_size(UI_BODY_REMS)
            .text_color(rgb(palette.text))
            .child(label),
    );
    for (detail, color) in [
        (description, palette.text_muted),
        (warning, palette.warning),
    ] {
        if let Some(detail) = detail {
            text = text.child(
                div()
                    .text_size(UI_CAPTION_REMS)
                    .line_height(UI_CAPTION_LINE)
                    .text_color(rgb(color))
                    .child(detail),
            );
        }
    }
    div()
        .w_full()
        .flex_shrink_0()
        .min_h(px(if has_details { 44. } else { 38. }))
        .py_2()
        .gap_4()
        .flex()
        .opacity(if enabled { 1. } else { 0.55 })
        .when(has_details, |row| row.items_start())
        .when(!has_details, |row| row.items_center())
        .child(text)
        .child(
            div()
                .flex_none()
                .when(has_details, |this| this.mt(px(2.)))
                .child(control),
        )
}

pub fn editor_switch_row(
    palette: ThemePalette,
    id: &'static str,
    label: impl Into<SharedString>,
    checked: bool,
    on_click: impl Fn(&bool, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    editor_toggle_row(palette, id, label, None, None, checked, true, on_click)
}

pub fn icon_action_button(
    palette: ThemePalette,
    id: impl Into<String>,
    label: &'static str,
    tooltip: impl Into<String>,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    icon_action_button_styled(palette, id, label, tooltip, None, false, on_click)
}
pub fn icon_action_button_styled(
    palette: ThemePalette,
    id: impl Into<String>,
    label: &'static str,
    tooltip: impl Into<String>,
    tint: Option<u32>,
    flip_vertical: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    // label may be a glyph fallback or an icons/*.svg path.
    let is_svg = label.starts_with("icons/") && label.ends_with(".svg");
    let tooltip = tooltip.into();
    let id = SharedString::from(id.into());
    let base_color = tint.unwrap_or(palette.text_muted);
    let hover_color = tint.unwrap_or(palette.text);
    // `svg()` takes its tint from its *own* computed style — GPUI starts every
    // element from `Style::default()`, so a glyph with no `text_color` of its own
    // resolves to `None` and is skipped entirely at paint time. The parent's
    // `text_color` only reaches real text. Hence the explicit color here, and the
    // group so hover still brightens the icon rather than only the background.
    div()
        .id(id.clone())
        .group(id.clone())
        .size(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
        .text_color(rgb(base_color))
        .cursor_pointer()
        .hover(move |this| {
            this.bg(rgb(palette.surface_elevated))
                .text_color(rgb(hover_color))
        })
        .on_click(on_click)
        .tooltip(move |window, cx| {
            zzclawterm_ui::ZzClawTooltip::new(tooltip.clone()).build(window, cx)
        })
        .when(is_svg, |this| {
            let mut icon = svg()
                .size(px(14.))
                .flex_none()
                .path(label)
                .text_color(rgb(base_color))
                .group_hover(id.clone(), move |this| this.text_color(rgb(hover_color)));
            if flip_vertical {
                icon = icon.with_transformation(gpui::Transformation::scale(gpui::size(1., -1.)));
            }
            this.child(icon)
        })
        .when(!is_svg, |this| this.child(label))
}

pub fn select_field(
    palette: ThemePalette,
    id: &'static str,
    label: impl Into<FieldLabel>,
    anchor: Option<gpui::ScrollAnchor>,
    control: ZzClawSelect,
) -> impl IntoElement {
    let label = label.into();
    div()
        .id(SharedString::from(id))
        .anchor_scroll(anchor)
        .min_w_0()
        .flex_1()
        .flex()
        .flex_col()
        .gap_1()
        .when(!label.is_empty(), |this| {
            this.child(field_caption(palette, &label))
        })
        .child(
            div()
                .id(SharedString::from(format!("{id}-container")))
                .flex_shrink_0()
                .min_w_0()
                .child(control),
        )
}

#[inline(never)]
pub fn rdp_switch_row_body(
    palette: ThemePalette,
    label: SharedString,
    description: Option<SharedString>,
    control: ZzClawSwitch,
) -> gpui::Div {
    div()
        .rounded_md()
        .border_1()
        .border_color(rgb(palette.border))
        .px_3()
        .py_2()
        .flex()
        .items_start()
        .justify_between()
        .gap_3()
        .child(
            div()
                .min_w_0()
                .flex_1()
                .child(div().text_xs().font_weight(FontWeight(500.)).child(label))
                .when_some(description, |this, description| {
                    this.child(
                        div()
                            .mt_1()
                            .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
                            .text_color(rgb(palette.text_muted))
                            .child(description),
                    )
                }),
        )
        .child(control)
}

#[inline(never)]
pub fn telnet_switch_row_body(
    palette: ThemePalette,
    label: SharedString,
    description: SharedString,
    enabled: bool,
    control: ZzClawSwitch,
) -> gpui::Div {
    div()
        .rounded_md()
        .border_1()
        .border_color(rgb(palette.border))
        .bg(rgb(palette.bg))
        .px_3()
        .py_2()
        .opacity(if enabled { 1.0 } else { 0.55 })
        .flex()
        .items_start()
        .justify_between()
        .gap_3()
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight(500.))
                        .text_color(rgb(palette.text))
                        .child(label),
                )
                .child(
                    div()
                        .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
                        .text_color(rgb(palette.text_muted))
                        .child(description),
                ),
        )
        .child(div().mt(px(2.)).flex_none().child(control))
}

#[inline(never)]
pub fn vnc_switch_row_body(
    palette: ThemePalette,
    label: SharedString,
    description: SharedString,
    control: ZzClawSwitch,
) -> gpui::Div {
    div()
        .rounded_md()
        .border_1()
        .border_color(rgb(palette.border))
        .px_3()
        .py_2()
        .flex()
        .items_start()
        .justify_between()
        .gap_3()
        .child(
            div()
                .min_w_0()
                .flex_1()
                .child(div().text_xs().font_weight(FontWeight(500.)).child(label))
                .child(
                    div()
                        .mt_1()
                        .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
                        .text_color(rgb(palette.text_muted))
                        .child(description),
                ),
        )
        .child(control)
}

#[cfg(test)]
mod tests {
    use super::{editor_row_list, editor_section_group, editor_switch_row, editor_toggle_row};
    use gpui::{Context, IntoElement, Render, TestAppContext, Window, div, prelude::*, px};
    use std::cell::Cell;
    use std::rc::Rc;
    use zzclawterm_ui::theme_palette;

    struct SwitchRowsFixture(Rc<Cell<usize>>);
    impl Render for SwitchRowsFixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let palette = theme_palette("github-dark");
            let mut rows = editor_row_list(palette);
            for (id, description, warning, enabled) in [
                ("plain", None, None, true),
                ("description", Some("Compatibility"), None, true),
                ("disabled", None, Some("Unavailable"), false),
                ("general", None, None, true),
            ] {
                let count = self.0.clone();
                let row = if id == "general" {
                    editor_switch_row(palette, id, id, false, move |_, _, _| {
                        count.set(count.get() + 1)
                    })
                    .into_any_element()
                } else {
                    editor_toggle_row(
                        palette,
                        id,
                        id,
                        description.map(Into::into),
                        warning.map(Into::into),
                        false,
                        enabled,
                        move |_, _, _| count.set(count.get() + 1),
                    )
                    .into_any_element()
                };
                rows = rows.child(div().debug_selector(move || id.into()).child(row));
            }
            div().w(px(420.)).child(editor_section_group(
                palette,
                Some("Group".into()),
                None,
                None,
                rows,
            ))
        }
    }

    #[gpui::test]
    fn switch_rows_keep_controls_interactive_and_disabled_switch_inert(cx: &mut TestAppContext) {
        cx.update(|cx| {
            zzclawterm_ui::apply_component_theme(
                theme_palette("github-dark"),
                gpui::font("Segoe UI"),
                px(16.),
                cx,
            )
        });
        let clicks = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view(|_, _| SwitchRowsFixture(clicks.clone()));
        cx.run_until_parked();
        for (id, expected) in [
            ("plain", 1),
            ("description", 2),
            ("disabled", 2),
            ("general", 3),
        ] {
            let bounds = cx.debug_bounds(id).unwrap();
            assert!(bounds.size.width > px(360.));
            // Switches are right aligned; use the top control row rather than the description's midpoint.
            cx.simulate_click(
                gpui::point(bounds.right() - px(16.), bounds.top() + px(18.)),
                Default::default(),
            );
            assert_eq!(clicks.get(), expected, "{id}");
        }
    }
}
