use std::rc::Rc;

use gpui::{Context, FontWeight, IntoElement, MouseButton, SharedString, div, prelude::*, px, rgb};
use zzclawterm_core::mac_address::{MacAddressCase, MacAddressFormat};
use zzclawterm_core::truncate_preview;
use zzclawterm_ui::typography::TerminalText as _;
use zzclawterm_ui::{ZzClawButton, ZzClawButtonVariant, ZzClawScrollable, ZzClawTooltip};

use crate::action_links::ActionLinkTarget;
use crate::features::ZzClawTermApp;
use crate::models::connections::ActionLinkGroup;

use super::helpers::{clamp_menu_position, terminal_ctx_item_with_icon};

/// The five MAC format samples run from 12 to 17 characters. At 12px mono the
/// longest natural button is 135px; pinning all rows to 144px keeps one hit
/// target and one hover surface, with slack for a different mono fallback.
const MAC_SAMPLE_WIDTH: f32 = 144.;
const GROUP_HEADER_HEIGHT: f32 = 52.;
const MENU_ROW_HEIGHT: f32 = 28.;
const MENU_PADDING: f32 = 4.;
const SUBMENU_WIDTH: f32 = 300.;

/// Split a MAC format sample into hex runs and separator runs so the
/// separators can be highlighted. Samples are pure ASCII, so byte offsets are
/// always char boundaries.
fn mac_sample_runs(sample: &str) -> Vec<(&str, bool)> {
    if sample.is_empty() {
        return Vec::new();
    }
    let mut runs = Vec::new();
    let mut start = 0;
    let mut is_separator = matches!(sample.as_bytes()[0], b'-' | b':' | b'.');
    for (index, byte) in sample.bytes().enumerate().skip(1) {
        let next_is_separator = matches!(byte, b'-' | b':' | b'.');
        if next_is_separator != is_separator {
            runs.push((&sample[start..index], is_separator));
            start = index;
            is_separator = next_is_separator;
        }
    }
    runs.push((&sample[start..], is_separator));
    runs
}

impl ZzClawTermApp {
    pub(in crate::features) fn action_link_menu_overlay(
        &mut self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let palette = self.theme_palette();
        let Some(menu) = self.terminal.menus.action_link_menu.clone() else {
            return div().into_any_element();
        };
        if !self.action_link_source_is_active(&menu.session_id) {
            return div().into_any_element();
        }
        let menu = Rc::new(menu);
        let grouped = menu
            .actions
            .iter()
            .any(|action| matches!(action.target, ActionLinkTarget::OpenNetworkTool { .. }));
        let is_mac = menu
            .actions
            .iter()
            .any(|action| action.mac_format.is_some());
        // MAC rows fit the shared menu width: the long sample sits on the left
        // and only a single `aa` chip sits on the right.
        let (viewport_w, viewport_h) = self.shell.viewport_size();
        let menu_width = 260_f32.min((viewport_w - 16.).max(0.));
        let max_height = 360_f32.min((viewport_h - 16.).max(0.));
        let (menu_x, menu_y) = clamp_menu_position(
            f32::from(menu.x),
            f32::from(menu.y),
            menu_width,
            max_height,
            viewport_w,
            viewport_h,
        );
        let mut submenu = None;
        let mut items = div()
            .max_h(px(max_height))
            .overflow_y_scrollbar()
            .py_1()
            .flex()
            .flex_col()
            .child(
                div()
                    .px_3()
                    .when(grouped, |header| {
                        header
                            .h(px(GROUP_HEADER_HEIGHT))
                            .flex_none()
                            .flex()
                            .flex_col()
                            .justify_center()
                    })
                    .when(!grouped, |header| header.py_2())
                    .border_b_1()
                    .border_color(rgb(palette.border))
                    .child(
                        div()
                            .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
                            .text_color(rgb(palette.text_muted))
                            .child(menu.kind_label.clone()),
                    )
                    .child(
                        div()
                            .mt_1()
                            .text_size(zzclawterm_ui::typography::UI_CAPTION_REMS)
                            .text_color(rgb(palette.text))
                            .child(truncate_preview(&menu.value, 42)),
                    ),
            );
        if is_mac {
            for (index, format) in MacAddressFormat::ALL.into_iter().enumerate() {
                let actions = menu
                    .actions
                    .iter()
                    .filter(|action| action.mac_format == Some(format))
                    .collect::<Vec<_>>();
                let Some(upper) = actions
                    .iter()
                    .find(|action| action.mac_case == Some(MacAddressCase::Upper))
                else {
                    continue;
                };
                let Some(lower) = actions
                    .iter()
                    .find(|action| action.mac_case == Some(MacAddressCase::Lower))
                else {
                    continue;
                };
                // The sample is itself the uppercase copy button: a click on the
                // text writes exactly the characters shown on the text.
                let sample = upper.target.text().to_owned();
                // Hex digits keep the ordinary text color; separators are red
                // and bold so the five formats read apart at a glance. The
                // composed runs replace only the visible label, so the button
                // keeps its pinned width, hit target and accessible name.
                let mut sample_runs = div()
                    .flex()
                    .items_center()
                    .debug_selector(move || format!("mac-sample-runs-{index}"));
                for (chunk, is_separator) in mac_sample_runs(&sample) {
                    let run = div()
                        .text_size(zzclawterm_ui::typography::UI_CAPTION_REMS)
                        .when(is_separator, |run| {
                            run.text_color(rgb(palette.danger))
                                .font_weight(FontWeight(700.))
                        })
                        .when(!is_separator, |run| run.text_color(rgb(palette.text)))
                        .child(chunk.to_owned());
                    sample_runs = sample_runs.child(run);
                }
                let upper_target = upper.target.clone();
                let upper_origin = menu.clone();
                let upper_hint = format!("{} {}", upper.label, upper_target.text());
                let upper_selector = format!("action-link-menu-{}", upper.id);
                let upper_button = ZzClawButton::new(
                    SharedString::from(upper_selector.clone()),
                    SharedString::from(sample),
                )
                .small()
                .compact()
                .variant(ZzClawButtonVariant::Ghost)
                .width(px(MAC_SAMPLE_WIDTH))
                .label_left()
                .cursor_pointer()
                .text_size(zzclawterm_ui::typography::UI_CAPTION_REMS)
                .text_color(rgb(palette.text))
                .rich_label(sample_runs)
                .accessibility_label(upper_hint.clone())
                .tooltip(upper_hint)
                .when(index == 0, |button| button.autofocus())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.execute_action_link_menu_action(
                        &upper_origin,
                        upper_target.clone(),
                        window,
                        cx,
                    );
                }));
                let lower_target = lower.target.clone();
                let lower_origin = menu.clone();
                let lower_hint = format!("{} {}", lower.label, lower_target.text());
                let lower_selector = format!("action-link-menu-{}", lower.id);
                // The chip carries a copy icon so a lone `aa` is not mistaken for
                // a case toggle; the hint names the exact lowercase string.
                let lower_button =
                    ZzClawButton::new(SharedString::from(lower_selector.clone()), "aa")
                        .small()
                        .compact()
                        .variant(ZzClawButtonVariant::Ghost)
                        .icon("icons/copy.svg")
                        .cursor_pointer()
                        .text_size(zzclawterm_ui::typography::UI_MICRO_REMS)
                        .text_color(rgb(palette.text_muted))
                        .accessibility_label(lower_hint.clone())
                        .tooltip(lower_hint)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.execute_action_link_menu_action(
                                &lower_origin,
                                lower_target.clone(),
                                window,
                                cx,
                            );
                        }));
                items = items.child(
                    div()
                        .px_3()
                        .py_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_none()
                                .debug_selector(move || upper_selector.clone())
                                .child(upper_button),
                        )
                        // The click target hugs the sample; the gap stays inert.
                        .child(div().flex_1())
                        .child(
                            div()
                                .flex_none()
                                .debug_selector(move || lower_selector.clone())
                                .child(lower_button),
                        ),
                );
            }
        } else {
            let mut panel_items = div()
                .max_h(px(max_height))
                .overflow_y_scrollbar()
                .py(px(MENU_PADDING))
                .flex()
                .flex_col();
            let mut panel_rows = 0;
            let mut anchor_index = 0;
            if grouped {
                for (index, (group, key, title, icon)) in [
                    (
                        ActionLinkGroup::NetworkTools,
                        "network",
                        rust_i18n::t!("terminal.actionLinkNetworkTools"),
                        "icons/network.svg",
                    ),
                    (
                        ActionLinkGroup::Connections,
                        "connections",
                        rust_i18n::t!("terminal.actionLinkConnections"),
                        "icons/conn/connect.svg",
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let open = menu.expanded == Some(group);
                    if open {
                        anchor_index = index;
                    }
                    let origin = menu.clone();
                    let row = terminal_ctx_item_with_icon(
                        palette,
                        format!("action-link-menu-group-{key}"),
                        title.to_string(),
                        Some(zzclawterm_ui::icons::IconDef::mono(
                            icon,
                            palette.text_muted,
                        )),
                        Some("›".to_string()),
                        cx.listener(move |this, _, _, cx| {
                            if !this.action_link_source_is_active(&origin.session_id) {
                                return;
                            }
                            if let Some(current) = this.terminal.menus.action_link_menu.as_mut()
                                && current == origin.as_ref()
                            {
                                current.expanded = (!open).then_some(group);
                                cx.notify();
                            }
                        }),
                    );
                    items = items.child(
                        div()
                            .flex_none()
                            .debug_selector(move || format!("action-link-menu-group-{key}"))
                            .when(open, |row| row.bg(rgb(palette.hover)))
                            .child(row),
                    );
                }
            }
            for action in &menu.actions {
                let group = ActionLinkGroup::for_target(&action.target).filter(|_| grouped);
                if group.is_some() && group != menu.expanded {
                    continue;
                }
                let target = action.target.clone();
                let command_preview = match &target {
                    ActionLinkTarget::ExecuteCommand(command) => Some(command.clone()),
                    _ => None,
                };
                let origin = menu.clone();
                let label = if action.is_default {
                    format!(
                        "{} ({})",
                        action.label,
                        rust_i18n::t!("terminal.actionLinkDefaultBadge")
                    )
                } else {
                    action.label.clone()
                };
                let row = terminal_ctx_item_with_icon(
                    palette,
                    format!("action-link-menu-{}", action.id),
                    label,
                    Some(zzclawterm_ui::icons::IconDef::mono(
                        match &target {
                            ActionLinkTarget::OpenUrl(_) => "icons/conn/connect.svg",
                            ActionLinkTarget::OpenNetworkTool { .. } => "icons/network.svg",
                            ActionLinkTarget::OpenConnection { kind, .. } => {
                                crate::action_links::connection_action_icon(*kind)
                            }
                            _ => "icons/fe/forward.svg",
                        },
                        palette.text_muted,
                    )),
                    None,
                    cx.listener(move |this, _, window, cx| {
                        this.execute_action_link_menu_action(&origin, target.clone(), window, cx);
                    }),
                )
                .when_some(command_preview, |row, command| {
                    row.tooltip(move |window, cx| {
                        let command = command.clone();
                        ZzClawTooltip::element(move |window, cx| {
                            div()
                                .max_w(px(
                                    (f32::from(window.viewport_size().width) - 48.).clamp(0., 420.)
                                ))
                                .terminal_text(cx)
                                .whitespace_normal()
                                .child(command.clone())
                        })
                        .build(window, cx)
                    })
                });
                if group.is_some() {
                    panel_items = panel_items.child(div().flex_none().child(row));
                    panel_rows += 1;
                } else {
                    items = items.child(row);
                }
            }

            if panel_rows > 0 {
                // A sibling shell escapes the primary panel's scroll clip.
                let width = SUBMENU_WIDTH.min((viewport_w - 16.).max(0.));
                let height =
                    (panel_rows as f32 * MENU_ROW_HEIGHT + MENU_PADDING * 2.).min(max_height);
                let right = menu_x + menu_width + MENU_PADDING;
                let left = if right + width <= viewport_w - 8. {
                    right
                } else {
                    menu_x - width - MENU_PADDING
                };
                let (x, y) = clamp_menu_position(
                    left,
                    menu_y + GROUP_HEADER_HEIGHT + anchor_index as f32 * MENU_ROW_HEIGHT,
                    width,
                    height,
                    viewport_w,
                    viewport_h,
                );
                submenu = Some(
                    div()
                        .id("action-link-submenu")
                        .debug_selector(|| "action-link-submenu".into())
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .w(px(width))
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(palette.border))
                        .bg(self.shell_surface_color(palette.surface))
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(panel_items),
                );
            }
        }
        div()
            .id(SharedString::from("action-link-menu-overlay"))
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .right_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.dismiss_action_link_menu(window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, window, cx| {
                    this.dismiss_action_link_menu(window, cx);
                }),
            )
            .child(
                div()
                    .id(SharedString::from("action-link-menu"))
                    .debug_selector(|| "action-link-menu".into())
                    .absolute()
                    .top(px(menu_y))
                    .left(px(menu_x))
                    .w(px(menu_width))
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(palette.border))
                    .bg(self.shell_surface_color(palette.surface))
                    .shadow_lg()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(items),
            )
            .children(submenu)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::mac_sample_runs;

    #[test]
    fn mac_sample_runs_keep_every_character_and_mark_only_separators() {
        for sample in [
            "AA-BB-CC-DD-EE-FF",
            "AABB-CCDD-EEFF",
            "AABB.CCDD.EEFF",
            "AA:BB:CC:DD:EE:FF",
            "AABBCCDDEEFF",
        ] {
            let runs = mac_sample_runs(sample);
            assert_eq!(
                runs.iter().map(|(chunk, _)| *chunk).collect::<String>(),
                sample,
                "{sample}"
            );
            for (chunk, is_separator) in runs {
                let all_separators = chunk.bytes().all(|byte| matches!(byte, b'-' | b':' | b'.'));
                assert_eq!(is_separator, all_separators, "run {chunk:?} in {sample}");
            }
        }
        assert!(mac_sample_runs("").is_empty());
        assert_eq!(
            mac_sample_runs("AA-BB-CC-DD-EE-FF")
                .iter()
                .filter(|(_, is_separator)| *is_separator)
                .count(),
            5
        );
        assert_eq!(
            mac_sample_runs("AABBCCDDEEFF")
                .iter()
                .filter(|(_, is_separator)| *is_separator)
                .count(),
            0
        );
    }
}
