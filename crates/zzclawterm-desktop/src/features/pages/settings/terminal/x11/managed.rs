use crate::features::pages::settings::global_search::item as settings_search_item;
use crate::features::pages::settings::panel::SettingsPanel;
use crate::features::pages::settings::{
    settings_preference_row, settings_preference_rows, settings_preference_section,
    settings_preference_toggle_row, settings_switch, settings_switch_with_enabled,
};
use crate::theme::ThemePalette;
use gpui::{Context, Div, IntoElement, SharedString, div, prelude::*, px, rgb};
use rust_i18n::t;
use zzclawterm_core::x11::X11Mode;
use zzclawterm_ui::icons::mono_icon;
use zzclawterm_ui::presentation::forms::{
    SETTINGS_CONTROL_WIDTH_PX, SETTINGS_PREFERENCE_GROUP_INSET_PX, SettingsPreferenceRows,
};
use zzclawterm_ui::typography::{
    UI_BODY_REMS, UI_CAPTION_LINE, UI_CAPTION_REMS, UI_WEIGHT_HEADING,
};
use zzclawterm_ui::{ZzClawButton, ZzClawSelectOption, ZzClawTooltip};
use zzclawterm_x11::manager::{LaunchOptions, ServerStatus};

impl SettingsPanel {
    pub(super) fn managed_x11_page(
        &mut self,
        modes: Vec<ZzClawSelectOption>,
        cx: &mut Context<Self>,
    ) -> Div {
        let summary = self.settings.summary();
        let uses_managed = summary.x11_mode.uses_managed(true, &summary.x11_display);
        let mut next = summary.x11_launch_options();
        if let Some(saved) = &self.x11_saved_options {
            next.executable = saved.executable.clone();
        }
        let pending = self
            .x11_saved_options
            .as_ref()
            .is_some_and(|saved| *saved != next);
        let palette = self.theme_palette();
        let display = self.x11_display_field(modes, cx);
        let rows = settings_preference_rows(palette)
            .child(settings_search_item("settings.x11Display", display, cx))
            .child(settings_search_item(
                "settings.x11ServerEnabled",
                self.x11_server_switch(uses_managed, pending, cx),
                cx,
            ))
            .child(settings_search_item(
                "x11.arguments",
                self.x11_arguments(&next, cx),
                cx,
            ));
        let rows = self.x11_launch_rows(rows, &next, cx);
        div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_3()
            .child(settings_search_item(
                "settings.x11ServerStatus",
                self.x11_status_section(),
                cx,
            ))
            .child(settings_search_item(
                "settings.x11",
                settings_preference_section(palette, None, None, rows),
                cx,
            ))
    }

    fn x11_display_field(&mut self, modes: Vec<ZzClawSelectOption>, cx: &mut Context<Self>) -> Div {
        let palette = self.theme_palette();
        let mode = &self.settings.summary().x11_mode;
        let description = match mode {
            X11Mode::Managed => t!("x11.managedDisplay"),
            X11Mode::Auto => t!("x11.autoDescription"),
            _ => t!("settings.x11DisplayDesc"),
        };
        let selected = mode.as_str().to_owned();
        let select =
            self.settings_select_control("settings.terminal.x11-mode", modes, selected, false, cx);
        let stacked = self.content_width
            < 2. * (SETTINGS_PREFERENCE_GROUP_INSET_PX + SETTINGS_CONTROL_WIDTH_PX) + 12.;
        div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .py_2()
            .child(
                div()
                    .text_size(UI_BODY_REMS)
                    .text_color(rgb(palette.text))
                    .child(t!("settings.x11Display")),
            )
            .child(caption(palette.text_muted, description))
            .child(
                div()
                    .min_w_0()
                    .mt_1()
                    .flex()
                    .gap_3()
                    .when(stacked, |row| row.flex_col())
                    .when(!stacked, |row| row.items_center().justify_between())
                    .child(
                        div()
                            .min_w_0()
                            .max_w(px(520.))
                            .when(stacked, |field| field.w_full())
                            .when(!stacked, |field| field.flex_1())
                            .child(
                                self.existing_text_input_box(
                                    "settings.terminal.x11-display",
                                    false,
                                ),
                            ),
                    )
                    .child(
                        div()
                            .w(px(SETTINGS_CONTROL_WIDTH_PX))
                            .max_w_full()
                            .flex_none()
                            .child(settings_search_item("x11.mode", select, cx)),
                    ),
            )
    }

    fn x11_server_switch(&self, uses_managed: bool, pending: bool, cx: &mut Context<Self>) -> Div {
        let palette = self.theme_palette();
        let running = matches!(
            self.x11_status,
            ServerStatus::Running { .. } | ServerStatus::Starting
        );
        let hint = match self.x11_status {
            ServerStatus::Failed(error) => {
                Some(crate::features::session::x11_service::error_message(error).into())
            }
            ServerStatus::Starting => Some(t!("settings.x11ServerStarting").into()),
            ServerStatus::Stopping => Some(t!("settings.x11ServerStoppingService").into()),
            _ if !uses_managed => Some(t!("x11.externalActive").into()),
            _ if !running && pending => Some(t!("x11.applyFirst").into()),
            _ => None,
        };
        let can_start = uses_managed
            && !pending
            && self.x11_saved_options.is_some()
            && !matches!(self.x11_status, ServerStatus::Stopping);
        settings_preference_toggle_row(
            palette,
            self.content_width,
            t!("settings.x11ServerEnabled"),
            hint,
            settings_switch_with_enabled(
                palette,
                "x11-server-enabled",
                running,
                running || can_start,
                cx.listener(move |panel, _, _, cx| {
                    panel.with_app(cx, |app, cx| {
                        if running {
                            if let Some(service) = app.x11_manager_service(cx) {
                                service.manager.request_stop();
                            }
                        } else {
                            app.start_x11_manually(cx);
                        }
                    });
                }),
            ),
        )
    }

    fn x11_status_section(&self) -> impl IntoElement + use<> {
        let palette = self.theme_palette();
        let (label, color) = match &self.x11_status {
            ServerStatus::NeverStarted => (
                t!("settings.x11ServerStatusNeverStarted"),
                palette.text_muted,
            ),
            ServerStatus::Stopped => (t!("settings.x11ServerStatusNotRunning"), palette.text_muted),
            ServerStatus::Starting => (t!("settings.x11ServerStarting"), palette.link),
            ServerStatus::Stopping => (t!("settings.x11ServerStoppingService"), palette.warning),
            ServerStatus::Failed(_) => (t!("settings.x11ServerFailed"), palette.danger),
            ServerStatus::Running { .. } => {
                (t!("settings.x11ServerStatusStartedByApp"), palette.success)
            }
        };
        let tooltip = status_tooltip(&label, &self.x11_status, self.x11_listeners.as_deref());
        let body = settings_preference_rows(palette)
            .child(
                div()
                    .py_2()
                    .text_size(UI_BODY_REMS)
                    .font_weight(UI_WEIGHT_HEADING)
                    .text_color(rgb(palette.text))
                    .child(t!("settings.x11ServerStatus")),
            )
            .child(
                div().w_full().flex().justify_center().py_2().child(
                    div()
                        .id("x11-status-icon")
                        .debug_selector(|| "x11-status-icon".into())
                        .tooltip(move |window, cx| {
                            ZzClawTooltip::new(tooltip.clone()).build(window, cx)
                        })
                        .child(mono_icon("icons/settings/x11.svg", rgb(color).into(), 56.)),
                ),
            );
        settings_preference_section(palette, None, None, body)
    }

    fn x11_arguments(&self, next: &LaunchOptions, cx: &mut Context<Self>) -> Div {
        let palette = self.theme_palette();
        let mut args = div().min_w_0().flex().flex_col();
        let next_args = next.arguments();
        let mut show_next = true;
        let mut restart = false;
        if let ServerStatus::Running { options, .. } = &self.x11_status {
            let current = options.arguments();
            show_next = current != next_args;
            restart = show_next || options.executable != next.executable;
            let mut current = current.join(" ");
            if let Some(display) = self.x11_status.display_number() {
                current = format!(":{display} {current}");
            }
            args = args.child(self.x11_arguments_row(
                "x11-active",
                t!("settings.x11ServerCurrentArgs").into(),
                current,
                cx,
            ));
        }
        if show_next {
            args = args
                .child(self.x11_arguments_row(
                    "x11-next",
                    t!("settings.x11ServerNextArgs").into(),
                    next_args.join(" "),
                    cx,
                ))
                .child(caption(palette.text_muted, t!("settings.x11ServerArgsPlaceholder")).pb_2());
        }
        args.when(restart, |body| {
            body.child(caption(palette.warning, t!("settings.x11ServerRestartHint")).pb_2())
        })
    }

    fn x11_launch_rows(
        &mut self,
        rows: SettingsPreferenceRows,
        next: &LaunchOptions,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = self.theme_palette();
        let width = self.content_width;
        let program = self.settings_select_control(
            "settings.terminal.x11-program",
            vec![
                ZzClawSelectOption::new("default", t!("settings.x11ServerPathSelectDefault")),
                ZzClawSelectOption::new("custom", t!("settings.x11ServerPathSelectCustom")),
            ],
            if next.executable.is_some() {
                "custom"
            } else {
                "default"
            },
            false,
            cx,
        );
        let path = div()
            .min_w_0()
            .flex()
            .flex_col()
            .child(settings_preference_row(
                palette,
                width,
                t!("settings.x11ServerPath"),
                next.executable
                    .is_some()
                    .then(|| t!("settings.x11ServerCustomSession").into()),
                program,
            ))
            .when(next.executable.is_some(), |body| {
                body.child(
                    div()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_2()
                        .pb_2()
                        .child(div().flex_1().min_w_0().child(program_name(
                            palette,
                            "x11-custom-path",
                            next,
                        )))
                        .child(
                            ZzClawButton::new("x11-browse", t!("settings.browse"))
                                .form_control()
                                .on_click(cx.listener(|panel, _, _, cx| {
                                    panel.with_app(cx, |app, cx| app.choose_x11_executable(cx));
                                })),
                        ),
                )
            });

        let mut dpi_values = vec![0, 96, 120, 144, 168, 192];
        if !dpi_values.contains(&next.dpi) {
            dpi_values.push(next.dpi);
            dpi_values.sort_unstable();
        }
        let dpi = self.settings_select_control(
            "settings.terminal.x11-dpi",
            dpi_values
                .into_iter()
                .map(|value| {
                    let label = if value == 0 {
                        t!("settings.x11ServerDpiAuto").to_string()
                    } else {
                        value.to_string()
                    };
                    ZzClawSelectOption::new(value.to_string(), label)
                })
                .collect(),
            next.dpi.to_string(),
            false,
            cx,
        );
        rows.child(settings_search_item("settings.x11ServerPath", path, cx))
            .child(settings_search_item(
                "settings.x11ServerTrayIcon",
                settings_preference_toggle_row(
                    palette,
                    width,
                    t!("settings.x11ServerTrayIcon"),
                    None,
                    settings_switch(
                        palette,
                        "x11-tray",
                        next.tray_icon,
                        cx.listener(|panel, _, _, cx| {
                            panel.with_app(cx, |app, cx| {
                                app.settings.toggle_x11_tray();
                                app.save_terminal_settings(cx);
                                cx.notify();
                            });
                        }),
                    ),
                ),
                cx,
            ))
            .child(settings_search_item(
                "x11.clipboard",
                settings_preference_toggle_row(
                    palette,
                    width,
                    t!("x11.clipboard"),
                    Some(t!("x11.clipboardDescription").into()),
                    settings_switch(
                        palette,
                        "x11-clipboard",
                        next.clipboard,
                        cx.listener(|panel, _, _, cx| panel.toggle_x11_clipboard(cx)),
                    ),
                ),
                cx,
            ))
            .child(settings_search_item(
                "settings.x11ServerPrimary",
                settings_preference_toggle_row(
                    palette,
                    width,
                    t!("settings.x11ServerPrimary"),
                    Some(t!("settings.x11ServerPrimaryDesc").into()),
                    settings_switch_with_enabled(
                        palette,
                        "x11-primary",
                        next.primary,
                        next.clipboard,
                        cx.listener(|panel, _, _, cx| {
                            panel.with_app(cx, |app, cx| {
                                app.settings.toggle_x11_primary();
                                app.save_terminal_settings(cx);
                                cx.notify();
                            });
                        }),
                    ),
                ),
                cx,
            ))
            .child(settings_search_item(
                "settings.x11ServerOpenGl",
                settings_preference_toggle_row(
                    palette,
                    width,
                    t!("settings.x11ServerOpenGl"),
                    Some(t!("settings.x11ServerOpenGlDesc").into()),
                    settings_switch(
                        palette,
                        "x11-opengl",
                        next.native_opengl,
                        cx.listener(|panel, _, _, cx| {
                            panel.with_app(cx, |app, cx| {
                                app.settings.toggle_x11_opengl();
                                app.save_terminal_settings(cx);
                                cx.notify();
                            });
                        }),
                    ),
                ),
                cx,
            ))
            .child(settings_search_item(
                "settings.x11ServerDpi",
                settings_preference_row(
                    palette,
                    width,
                    t!("settings.x11ServerDpi"),
                    Some(t!("settings.x11ServerDpiDesc").into()),
                    dpi,
                ),
                cx,
            ))
    }

    fn x11_arguments_row(
        &self,
        id: &'static str,
        label: SharedString,
        arguments: String,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = self.theme_palette();
        let copy = arguments.clone();
        div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .py_2()
            .debug_selector(move || id.into())
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .text_size(UI_BODY_REMS)
                            .text_color(rgb(palette.text))
                            .child(label),
                    )
                    .child(
                        ZzClawButton::new(id, t!("settings.x11ServerCopyArgs"))
                            .form_control()
                            .on_click(cx.listener(move |panel, _, window, cx| {
                                panel.with_app(cx, |app, cx| {
                                    app.copy_text_with_feedback_at(
                                        Some(window.window_handle()),
                                        id,
                                        copy.clone(),
                                        cx,
                                    );
                                });
                            })),
                    ),
            )
            .child(
                caption(palette.text_muted, arguments)
                    .font_family(crate::features::shell::gpui_code_font_family()),
            )
    }
}

fn status_tooltip(
    label: &str,
    status: &ServerStatus,
    listeners: Option<&[String]>,
) -> SharedString {
    let mut lines = vec![label.to_owned()];
    if let Some(display) = status.display_number() {
        lines.push(format!(
            "{}: {display}",
            t!("settings.x11ServerDisplayLabel")
        ));
        lines.push(String::new());
        lines.push(t!("settings.x11ServerListening").to_string());
        match listeners {
            None => lines.push(t!("settings.x11ServerListenersUnknown").to_string()),
            Some([]) => lines.push(t!("settings.x11ServerNoListeners").to_string()),
            Some(addresses) => {
                lines.extend_from_slice(addresses);
                lines.push(t!("settings.x11ServerFirewallHint").to_string());
            }
        }
    } else if let ServerStatus::Failed(error) = status {
        lines.push(crate::features::session::x11_service::error_message(*error));
    }
    lines.join("\n").into()
}

fn caption(color: u32, text: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .text_size(UI_CAPTION_REMS)
        .line_height(UI_CAPTION_LINE)
        .text_color(rgb(color))
        .child(text.into())
}

fn program_name(
    palette: ThemePalette,
    id: &'static str,
    options: &LaunchOptions,
) -> impl IntoElement {
    let path = options.executable.as_ref().map_or_else(
        || t!("settings.x11ServerPathSelectDefault").to_string(),
        |path| path.display().to_string(),
    );
    caption(palette.text_muted, path.clone())
        .truncate()
        .id(id)
        .tooltip(move |window, cx| ZzClawTooltip::new(path.clone()).build(window, cx))
}

#[cfg(test)]
mod tests {
    use super::status_tooltip;
    use rust_i18n::t;
    use zzclawterm_core::x11::X11Endpoint;
    use zzclawterm_x11::manager::ServerStatus;

    #[test]
    fn x11_tooltip_separates_display_number_and_listeners_and_drops_stale_addresses() {
        zzclawterm_i18n::preload().unwrap();
        let running = ServerStatus::Running {
            endpoint: X11Endpoint::Tcp {
                host: "127.0.0.1".into(),
                port: 6000,
            },
            options: Default::default(),
            channels: 2,
        };
        let addresses = [
            "127.0.0.1:0.0 (Loopback)".to_owned(),
            "192.0.2.5:0.0 (Ethernet)".to_owned(),
        ];
        let tooltip = status_tooltip("running", &running, Some(&addresses));
        let lines: Vec<_> = tooltip.lines().collect();
        assert_eq!(
            lines[1],
            format!("{}: 0", t!("settings.x11ServerDisplayLabel"))
        );
        assert_eq!(lines[2], "");
        assert_eq!(lines[3], t!("settings.x11ServerListening"));
        assert_eq!(&lines[4..6], &addresses);
        assert_eq!(lines.last().unwrap(), &t!("settings.x11ServerFirewallHint"));
        let unknown = status_tooltip("running", &running, None);
        let empty = status_tooltip("running", &running, Some(&[]));
        assert!(unknown.ends_with(t!("settings.x11ServerListenersUnknown").as_ref()));
        assert!(empty.ends_with(t!("settings.x11ServerNoListeners").as_ref()));
        assert_eq!(
            status_tooltip("stopped", &ServerStatus::Stopped, Some(&addresses)).as_ref(),
            "stopped"
        );
    }
}
