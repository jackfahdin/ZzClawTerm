use crate::features::{
    ZzClawTermApp, runtime_jobs::await_blocking_result, text_inputs::TextInputSetup,
    transfers::IdentityOptions,
};
use crate::theme::ThemePalette;
use gpui::{
    AnyElement, Context, IntoElement, ListSizingBehavior, MouseButton, Window, div, prelude::*, px,
    rgb, svg, uniform_list,
};
use rust_i18n::t;
use zzclawterm_files::sftp::{SftpIdentityKind, SftpRemoteIdentity};
use zzclawterm_ui::{
    ZzClawIconButton, ZzClawPopover, ZzClawPopoverAlign, ZzClawPopoverGroup,
    ZzClawPopoverPlacement, ZzClawScrollable,
};

fn field_name(kind: SftpIdentityKind) -> &'static str {
    match kind {
        SftpIdentityKind::Owner => "owner",
        SftpIdentityKind::Group => "group",
    }
}

fn matches_identity(item: &SftpRemoteIdentity, query: &str) -> bool {
    query.is_empty()
        || item.name.to_lowercase().contains(query)
        || item.id.to_string().contains(query)
}

impl ZzClawTermApp {
    fn toggle_property_identity(
        &mut self,
        kind: SftpIdentityKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((request, _, _)) = self.transfer.identity_options(kind) {
            self.transfer.close_identity_picker(request);
            cx.notify();
            return;
        }
        let Some(request) = self.transfer.open_identity_picker(kind) else {
            return;
        };
        let _ = self.focus_text_input_if_present(
            &format!("transfer.properties.{}", field_name(kind)),
            window,
            cx,
        );
        let target = self.transfer.properties_target().cloned();
        let session = self
            .transfer
            .properties_dialog()
            .and_then(|state| state.session_id.clone());
        let service = match (&target, &session) {
            (Some(target), _) if self.file_manager_properties_target_available(target, cx) => self
                .file_browser_service_for_endpoint(&target.endpoint)
                .ok(),
            (None, Some(id)) => self.file_browser_service_for_session(id).ok(),
            _ => None,
        };
        let Some(service) = service else {
            self.transfer.complete_identity_picker(request, None);
            cx.notify();
            return;
        };
        let access = session
            .as_deref()
            .and_then(|id| self.file_access_generation(id));
        let job = self
            .blocking_jobs
            .submit_task("sftp-identity-catalog", move |_| {
                service.identity_catalog(kind)
            });
        cx.spawn(async move |app, cx| {
            let entries = await_blocking_result(job).await.ok();
            let _ = app.update(cx, |app, cx| {
                let current = target
                    .as_ref()
                    .is_none_or(|target| app.file_manager_properties_target_available(target, cx))
                    && session
                        .as_deref()
                        .and_then(|id| app.file_access_generation(id))
                        == access;
                let changed = if current {
                    app.transfer.complete_identity_picker(request, entries)
                } else {
                    app.transfer.close_identity_picker(request)
                };
                if changed {
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn property_identity_input(
        &mut self,
        kind: SftpIdentityKind,
        value: &str,
        editable: bool,
        saving: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = self.theme_palette();
        let field = field_name(kind);
        let label = match kind {
            SftpIdentityKind::Owner => t!("fileExplorer.owner"),
            SftpIdentityKind::Group => t!("fileExplorer.group"),
        };
        let input = self.text_input_box(
            format!("transfer.properties.{field}"),
            value,
            TextInputSetup::placeholder(label.clone()),
            cx,
        );
        if !editable {
            return input.into_any_element();
        }
        let picker = self.transfer.identity_options(kind);
        let open = picker.is_some();
        let trigger_id = format!("transfer-properties-{field}-picker");
        let trigger = div()
            .debug_selector({
                let selector = trigger_id.clone();
                move || selector.clone()
            })
            .flex()
            .items_center()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                ZzClawIconButton::new(
                    trigger_id,
                    if open {
                        "icons/chevron-up.svg"
                    } else {
                        "icons/chevron-down.svg"
                    },
                )
                .size(px(22.))
                .icon_size(px(14.))
                .radius(px(4.))
                .color(rgb(if open {
                    palette.text
                } else {
                    palette.text_muted
                }))
                .disabled(saving)
                .toggled(open)
                .tab_stop(false)
                .tooltip(label.to_string())
                .on_click(cx.listener(move |app, _, window, cx| {
                    cx.stop_propagation();
                    app.toggle_property_identity(kind, window, cx);
                })),
            );
        let input = input.trailing(trigger);
        let mut list = div().flex().flex_col().pl(px(4.)).pr(px(14.));
        let row_height = self.effective_ui_metrics().menu_row_height();
        if let Some((request, filtering, options)) = picker {
            let query = if filtering {
                value.trim().to_lowercase()
            } else {
                String::new()
            };
            let message = match options {
                IdentityOptions::Loading => Some(t!("fileExplorer.loading")),
                IdentityOptions::Unavailable => Some(t!("fileExplorer.identityListUnavailable")),
                IdentityOptions::Available(entries) => {
                    let positions: Vec<_> = entries
                        .iter()
                        .enumerate()
                        .filter_map(|(index, item)| matches_identity(item, &query).then_some(index))
                        .collect();
                    if positions.is_empty() {
                        Some(t!("fileExplorer.noMatchingIdentity"))
                    } else {
                        let entries = entries.clone();
                        let value = value.trim().to_owned();
                        let scroll = self
                            .transfer
                            .identity_scroll()
                            .expect("open picker owns scroll");
                        let height = positions.len().min(8) as f32 * row_height;
                        let rows = uniform_list(
                            format!("property-identities-{field}"),
                            positions.len(),
                            cx.processor(move |app, range: std::ops::Range<usize>, _, cx| {
                                range
                                    .map(|index| {
                                        app.property_identity_row(
                                            (request, field),
                                            &entries[positions[index]],
                                            &value,
                                            row_height,
                                            palette,
                                            cx,
                                        )
                                    })
                                    .collect::<Vec<_>>()
                            }),
                        )
                        .size_full()
                        .with_sizing_behavior(ListSizingBehavior::Auto)
                        .track_scroll(&scroll);
                        list = list.child(
                            div()
                                .id(format!("identity-scroll-{field}"))
                                .w_full()
                                .h(px(height))
                                .child(rows)
                                .vertical_scrollbar(&scroll),
                        );
                        None
                    }
                }
            };
            if let Some(message) = message {
                list = list.child(
                    div()
                        .px_2()
                        .py_2()
                        .text_xs()
                        .text_color(rgb(palette.text_muted))
                        .child(message),
                );
            }
        }
        let content = div()
            .debug_selector(move || format!("transfer-properties-{field}-menu"))
            .w(px(304.))
            .py(px(4.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(palette.border))
            .bg(rgb(palette.surface))
            .shadow_md()
            .child(list);
        let request = picker.map(|(request, _, _)| request);
        let input = input.when_some(request, |input, request| {
            let app = cx.weak_entity();
            input.on_escape(move |_, cx| {
                let _ = app.update(cx, |app, cx| {
                    if app.transfer.close_identity_picker(request) {
                        cx.notify();
                    }
                });
            })
        });
        let app = cx.weak_entity();
        ZzClawPopover::new(
            format!("transfer-properties-{field}-popover"),
            input,
            content,
        )
        .placement(ZzClawPopoverPlacement::Bottom)
        .align(ZzClawPopoverAlign::Start)
        .offset(px(4.))
        .appearance(false)
        .trigger_click(false)
        .dismissal_group_root(&ZzClawPopoverGroup::default())
        .open(open)
        .on_open_change(move |visible, _, cx| {
            if !*visible && let Some(request) = request {
                let _ = app.update(cx, |app, cx| {
                    if app.transfer.close_identity_picker(request) {
                        cx.notify();
                    }
                });
            }
        })
        .into_any_element()
    }

    fn property_identity_row(
        &self,
        (request, field): (u64, &'static str),
        item: &SftpRemoteIdentity,
        value: &str,
        height: f32,
        palette: ThemePalette,
        cx: &Context<Self>,
    ) -> AnyElement {
        let id = item.id;
        let selected = value
            .parse::<u32>()
            .map_or_else(|_| value == item.name, |number| number == id);
        let selector = format!("transfer-properties-identity-{field}-{id}");
        div()
            .id(selector.clone())
            .debug_selector(move || selector.clone())
            .w_full()
            .h(px(height))
            .flex_none()
            .px_2()
            .rounded(px(5.))
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .when(selected, |row| row.bg(rgb(palette.surface_elevated)))
            .hover(|row| row.bg(rgb(palette.hover)))
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(cx.listener(move |app, _, _, cx| {
                cx.stop_propagation();
                if app.transfer.select_property_identity(request, id) {
                    app.sync_transfer_properties_inputs(cx);
                    cx.notify();
                }
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(rgb(if selected {
                        palette.accent
                    } else {
                        palette.text
                    }))
                    .child(item.name.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(rgb(palette.text_muted))
                    .child(id.to_string()),
            )
            .child(div().w(px(14.)).flex_none().when(selected, |slot| {
                slot.child(
                    svg()
                        .path("icons/check.svg")
                        .size(px(14.))
                        .text_color(rgb(palette.accent)),
                )
            }))
            .into_any_element()
    }
}
