//! Stateless layout editor. The host owns preferences, validation and persistence.
use crate::icons::mono_icon;
use crate::{ThemePalette, ZzClawButton, ZzClawButtonVariant, ZzClawIconButton, ZzClawSwitch};
use gpui::{
    App, Context, IntoElement, Point, Render, SharedString, Window, div, prelude::*, px, rgb, rgba,
};
use std::rc::Rc;
use zzclawterm_core::models::settings::action_layout::{ActionRegion, LayoutEdit};

type EditHandler = Rc<dyn Fn(LayoutEdit, &mut Window, &mut App)>;

pub struct HeaderLayout {
    pub rows: Vec<LayoutRow>,
    pub header: SharedString,
    pub toolbar: SharedString,
    pub to_header: SharedString,
    pub to_toolbar: SharedString,
}

#[derive(Clone)]
pub struct LayoutRow {
    pub id: &'static str,
    pub label: SharedString,
    pub visible: bool,
}

pub struct LayoutEditorLabels {
    pub hint: SharedString,
    pub reset: SharedString,
    pub up: SharedString,
    pub down: SharedString,
    pub visibility: SharedString,
}

#[derive(Clone)]
struct LayoutDrag {
    scope: &'static str,
    index: usize,
    region: ActionRegion,
    id: &'static str,
    label: SharedString,
    palette: ThemePalette,
}
struct LayoutDragPreview {
    drag: LayoutDrag,
    position: Point<gpui::Pixels>,
}
impl Render for LayoutDragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .left(self.position.x)
            .top(self.position.y)
            .px_3()
            .py_2()
            .rounded_md()
            .bg(rgb(self.drag.palette.surface_elevated))
            .text_color(rgb(self.drag.palette.text))
            .child(self.drag.label.clone())
    }
}

pub fn layout_editor(
    scope: &'static str,
    palette: ThemePalette,
    rows: Vec<LayoutRow>,
    header: Option<HeaderLayout>,
    is_default: bool,
    labels: LayoutEditorLabels,
    on_edit: impl Fn(LayoutEdit, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let handler: EditHandler = Rc::new(on_edit);
    let reset = handler.clone();
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x_2()
                .gap_y_1()
                .child(
                    div()
                        .max_w_full()
                        .text_size(crate::typography::UI_CAPTION_REMS)
                        .text_color(rgb(palette.text_muted))
                        .child(labels.hint.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .ml_auto()
                        .debug_selector(move || format!("{scope}-reset"))
                        .child(
                            ZzClawButton::new(format!("{scope}-reset"), labels.reset.clone())
                                .variant(ZzClawButtonVariant::Ghost)
                                .small()
                                .disabled(is_default)
                                .on_click(move |_, window, cx| {
                                    reset(LayoutEdit::Reset, window, cx)
                                }),
                        ),
                ),
        )
        .map(|editor| {
            let list = |region, rows, move_label| {
                layout_list(
                    scope,
                    palette,
                    region,
                    rows,
                    &labels,
                    move_label,
                    handler.clone(),
                )
            };
            if let Some(header) = header {
                let heading = |label| {
                    div()
                        .text_size(crate::typography::UI_COMPACT_REMS)
                        .text_color(rgb(palette.text_muted))
                        .child(label)
                };
                editor
                    .child(heading(header.header))
                    .child(list(
                        ActionRegion::Header,
                        header.rows,
                        Some(header.to_toolbar),
                    ))
                    .child(heading(header.toolbar))
                    .child(list(ActionRegion::Toolbar, rows, Some(header.to_header)))
            } else {
                editor.child(list(ActionRegion::Toolbar, rows, None))
            }
        })
}

fn layout_list(
    scope: &'static str,
    palette: ThemePalette,
    region: ActionRegion,
    rows: Vec<LayoutRow>,
    labels: &LayoutEditorLabels,
    move_label: Option<SharedString>,
    handler: EditHandler,
) -> gpui::Div {
    let count = rows.len();
    let (prefix, other, icon) = match region {
        ActionRegion::Toolbar => ("", ActionRegion::Header, "icons/chevron-up.svg"),
        ActionRegion::Header => ("header-", ActionRegion::Toolbar, "icons/chevron-down.svg"),
    };
    let empty_drop = handler.clone();
    div()
        .bg(rgb(palette.input))
        .rounded_md()
        .border_1()
        .border_color(rgba(palette.card_border_rgba()))
        .overflow_hidden()
        .flex()
        .flex_col()
        .when(count == 0 && move_label.is_some(), |list| {
            list.child(
                div()
                    .id(SharedString::from(format!("{scope}-{prefix}empty")))
                    .debug_selector(move || format!("{scope}-{prefix}empty"))
                    .h(px(36.))
                    .w_full()
                    .drag_over::<LayoutDrag>(move |el, drag, _, _| {
                        if drag.scope == scope {
                            el.bg(rgb(palette.hover))
                        } else {
                            el
                        }
                    })
                    .on_drop(move |drag: &LayoutDrag, window, cx| {
                        if drag.scope == scope {
                            empty_drop(
                                LayoutEdit::MoveTo {
                                    id: drag.id.into(),
                                    index: 0,
                                    region,
                                },
                                window,
                                cx,
                            );
                        }
                    }),
            )
        })
        .children(rows.into_iter().enumerate().map(|(index, row)| {
            let drag = LayoutDrag {
                scope,
                index,
                region,
                id: row.id,
                label: row.label.clone(),
                palette,
            };
            let drop_handler = handler.clone();
            let moves = [
                (
                    "up",
                    "icons/fe/up.svg",
                    labels.up.clone(),
                    index.checked_sub(1),
                ),
                (
                    "down",
                    "icons/arrow-down.svg",
                    labels.down.clone(),
                    (index + 1 < count).then_some(index + 1),
                ),
            ];
            let visibility = handler.clone();
            let relocate = handler.clone();
            let id = row.id;
            div()
                .id(SharedString::from(format!("{scope}-{prefix}row-{id}")))
                .debug_selector(move || format!("{scope}-{prefix}row-{id}"))
                .h(px(36.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .when(index + 1 < count, |el| {
                    el.border_b_1()
                        .border_color(rgba(palette.divider_border_rgba()))
                })
                .drag_over::<LayoutDrag>(move |el, drag, _, _| {
                    if drag.scope == scope && drag.id != id {
                        // Move uses the final index after removing the source row.
                        let target = el.bg(rgb(palette.hover)).border_color(rgb(palette.primary));
                        if drag.region == region && drag.index < index {
                            target.border_b_2()
                        } else {
                            target.border_b_0().border_t_2()
                        }
                    } else {
                        el
                    }
                })
                .on_drop(move |drag: &LayoutDrag, window, cx| {
                    if drag.scope == scope && drag.id != id {
                        drop_handler(
                            LayoutEdit::MoveTo {
                                region,
                                id: drag.id.into(),
                                index,
                            },
                            window,
                            cx,
                        );
                    }
                })
                .child(
                    div()
                        .id(SharedString::from(format!("{scope}-{prefix}drag-{id}")))
                        .debug_selector(move || format!("{scope}-{prefix}drag-{id}"))
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .gap_2()
                        .cursor_grab()
                        .on_drag(drag, |drag, position, _, cx| {
                            cx.new(|_| LayoutDragPreview {
                                drag: drag.clone(),
                                position,
                            })
                        })
                        .child(mono_icon(
                            "icons/drag.svg",
                            rgb(palette.text_muted).into(),
                            14.,
                        ))
                        .child(
                            div()
                                .truncate()
                                .text_size(crate::typography::UI_COMPACT_REMS)
                                .text_color(rgb(palette.text))
                                .child(row.label),
                        ),
                )
                .children(moves.map(|(direction, icon, tooltip, target)| {
                    let handler = handler.clone();
                    div()
                        .debug_selector(move || format!("{scope}-{prefix}{direction}-{id}"))
                        .child(
                            ZzClawIconButton::new(
                                format!("{scope}-{prefix}{direction}-{id}"),
                                icon,
                            )
                            .size(px(26.))
                            .icon_size(px(15.))
                            .color(rgb(palette.text_muted))
                            .tooltip(tooltip)
                            .disabled(target.is_none())
                            .on_click(move |_, window, cx| {
                                if let Some(index) = target {
                                    handler(
                                        LayoutEdit::MoveTo {
                                            region,
                                            id: id.into(),
                                            index,
                                        },
                                        window,
                                        cx,
                                    );
                                }
                            }),
                        )
                }))
                .when_some(move_label.clone(), |el, label| {
                    el.child(
                        div()
                            .debug_selector(move || format!("{scope}-{prefix}move-{id}"))
                            .child(
                                ZzClawIconButton::new(format!("{scope}-{prefix}move-{id}"), icon)
                                    .size(px(26.))
                                    .icon_size(px(15.))
                                    .color(rgb(palette.text_muted))
                                    .tooltip(label)
                                    .on_click(move |_, window, cx| {
                                        relocate(
                                            LayoutEdit::MoveTo {
                                                id: id.into(),
                                                index: usize::MAX,
                                                region: other,
                                            },
                                            window,
                                            cx,
                                        );
                                    }),
                            ),
                    )
                })
                .child(
                    div()
                        .debug_selector(move || format!("{scope}-{prefix}visible-{id}"))
                        .child(
                            ZzClawSwitch::new(format!("{scope}-{prefix}visible-{id}"))
                                .checked(row.visible)
                                .tooltip(labels.visibility.clone())
                                .on_click(move |_, window, cx| {
                                    visibility(
                                        LayoutEdit::Visibility {
                                            id: id.into(),
                                            visible: !row.visible,
                                        },
                                        window,
                                        cx,
                                    )
                                }),
                        ),
                )
        }))
}

#[cfg(test)]
mod tests;
