use super::super::{
    settings_preference_row, settings_preference_rows, settings_preference_section,
    settings_preference_toggle_row, settings_switch, settings_switch_with_enabled,
};
use super::general::terminal_settings_field_meta;
use crate::features::pages::settings::global_search::item as settings_search_item;
use crate::features::pages::settings::panel::SettingsPanel;
use crate::theme::ThemePalette;
use gpui::{ClipboardItem, Context, IntoElement, SharedString, div, prelude::*, px, rgb};
use rust_i18n::t;
use zzclawterm_ui::{ZzClawButton, ZzClawSelectOption};
use zzclawterm_x11::manager::ServerStatus;

impl SettingsPanel {
    pub(super) fn x11_display_rows(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = self.theme_palette();
        let x11_display_input = self
            .existing_text_input_box("settings.terminal.x11-display", false)
            .into_any_element();

        let managed = cfg!(all(windows, target_arch = "x86_64"));
        settings_preference_rows(palette)
            .child(settings_search_item(
                "x11.mode",
                settings_preference_row(
                    palette,
                    self.content_width,
                    t!("x11.mode"),
                    Some(SharedString::from(if managed {
                        t!("x11.sharedDescription")
                    } else {
                        t!("settings.x11ServerSystemProvided")
                    })),
                    self.settings_select_control(
                        "settings.terminal.x11-mode",
                        {
                            let mut modes = vec![
                                ZzClawSelectOption::new("auto", t!("x11.auto")),
                                ZzClawSelectOption::new("external", t!("x11.external")),
                            ];
                            if cfg!(all(windows, target_arch = "x86_64")) {
                                modes.push(ZzClawSelectOption::new("managed", t!("x11.managed")));
                            }
                            modes
                        },
                        self.settings
                            .summary()
                            .x11_mode
                            .for_host()
                            .as_str()
                            .to_owned(),
                        false,
                        cx,
                    ),
                )
                .into_any_element(),
                cx,
            ))
            .when(cfg!(all(windows, target_arch = "x86_64")), |this| {
                this.child(settings_search_item(
                    "x11.clipboard",
                    settings_preference_toggle_row(
                        palette,
                        self.content_width,
                        t!("x11.clipboard"),
                        Some(SharedString::from(t!("x11.clipboardDescription"))),
                        settings_switch(
                            palette,
                            "x11-clipboard",
                            self.settings.summary().x11_clipboard,
                            cx.listener(|this, _, _, cx| this.toggle_x11_clipboard(cx)),
                        ),
                    )
                    .into_any_element(),
                    cx,
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(settings_search_item(
                        "settings.x11Display",
                        terminal_settings_field_meta(
                            palette,
                            "settings-x11-display-help",
                            t!("settings.x11Display"),
                            t!("settings.x11DisplayDesc"),
                            if managed {
                                t!("settings.x11DisplayHelp")
                            } else {
                                t!("settings.x11ServerSystemProvided")
                            },
                        )
                        .into_any_element(),
                        cx,
                    ))
                    .child(div().w_full().max_w(px(520.)).child(x11_display_input)),
            )
    }

    pub(in crate::features) fn terminal_x11_settings_section(
        &mut self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let palette = self.theme_palette();
        let rows = self.x11_display_rows(cx).into_any_element();
        let mut options = self.settings.summary().x11_launch_options();
        options.executable = self.x11_executable.clone();
        let page = div().flex().flex_col().gap_6().child(settings_search_item(
            "settings.x11",
            settings_preference_section(palette, Some(t!("settings.x11")), None, rows)
                .into_any_element(),
            cx,
        ));
        if !cfg!(all(windows, target_arch = "x86_64")) {
            return page;
        }
        let status = self.x11_status.clone();
        let running = matches!(status, ServerStatus::Running { .. });
        let auto = self
            .settings
            .summary()
            .x11_mode
            .uses_managed(true, &self.settings.summary().x11_display);
        let label = match &status {
            ServerStatus::Stopped => t!("settings.x11ServerStatusNotRunning").to_string(),
            ServerStatus::Starting => t!("settings.x11ServerStarting").to_string(),
            ServerStatus::Stopping => t!("settings.x11ServerStoppingService").to_string(),
            ServerStatus::Failed(error) => format!(
                "{}: {}",
                t!("settings.x11ServerFailed"),
                crate::features::session::x11_service::error_message(*error)
            ),
            ServerStatus::Running { .. } => t!("settings.x11ServerStatusStartedByApp").to_string(),
        };
        let mut buttons = div().flex().gap_2();
        if running || matches!(status, ServerStatus::Starting) {
            buttons = buttons.child(
                ZzClawButton::new("x11-stop", t!("settings.x11ServerStop")).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.with_app(cx, |app, cx| {
                            if let Some(service) = app.x11_manager_service(cx) {
                                service.manager.request_stop();
                            }
                        });
                    },
                )),
            );
        } else if auto && !matches!(status, ServerStatus::Stopping) {
            buttons = buttons.child(
                ZzClawButton::new("x11-start", t!("settings.x11ServerStart")).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.with_app(cx, |app, cx| app.start_x11_manually(cx))
                    }),
                ),
            );
        }
        let mut info = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(settings_preference_row(
                palette,
                self.content_width,
                t!("settings.x11ServerStatus"),
                Some(label.into()),
                buttons,
            ));
        if let ServerStatus::Running {
            endpoint,
            options: active,
            ..
        } = &status
        {
            if let zzclawterm_core::x11::X11Endpoint::Tcp { host, port } = endpoint {
                info = info.child(format!(
                    "{} :{} ({host}:{port})",
                    t!("settings.x11ServerListening"),
                    port.saturating_sub(6000)
                ));
            }
            info = info
                .child(active.executable.as_ref().map_or_else(
                    || "ZzXsrv / vcxsrv.exe".to_owned(),
                    |p| p.display().to_string(),
                ))
                .child(arguments_row(
                    palette,
                    "x11-active",
                    t!("settings.x11ServerCurrentArgs").to_string(),
                    active.arguments().join(" "),
                ));
            if active != &options {
                info = info.child(t!("settings.x11ServerRestartHint"));
            }
        }
        let page = page.child(settings_search_item(
            "settings.x11ServerStatus",
            info.into_any_element(),
            cx,
        ));
        let path = options.executable.as_ref().map_or_else(
            || t!("settings.x11ServerPathSelectDefault").to_string(),
            |p| p.display().to_string(),
        );
        let picker = div()
            .flex()
            .gap_2()
            .when(options.executable.is_some(), |row| {
                row.child(
                    ZzClawButton::new("x11-default", t!("settings.x11ServerPathSelectDefault"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.with_app(cx, |app, cx| {
                                if let Some(service) = app.x11_manager_service(cx) {
                                    service.manager.choose_executable(None)
                                }
                            })
                        })),
                )
            })
            .child(
                ZzClawButton::new("x11-custom", t!("settings.x11ServerPathSelectCustom")).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.with_app(cx, |app, cx| app.choose_x11_executable(cx))
                    }),
                ),
            );
        let mut rows = settings_preference_rows(palette).child(settings_search_item(
            "settings.x11ServerPath",
            settings_preference_row(
                palette,
                self.content_width,
                t!("settings.x11ServerPath"),
                Some(format!("{} · {}", path, t!("settings.x11ServerCustomSession")).into()),
                picker,
            )
            .into_any_element(),
            cx,
        ));

        rows = rows.child(settings_search_item(
            "settings.x11ServerTrayIcon",
            settings_preference_toggle_row(
                palette,
                self.content_width,
                t!("settings.x11ServerTrayIcon"),
                None,
                settings_switch_with_enabled(
                    palette,
                    "x11-tray",
                    options.tray_icon,
                    true,
                    cx.listener(|this, _, _, cx| {
                        this.with_app(cx, |app, cx| {
                            app.settings.toggle_x11_tray();
                            app.save_terminal_settings(cx);
                            cx.notify();
                        });
                    }),
                ),
            )
            .into_any_element(),
            cx,
        ));

        rows = rows.child(settings_search_item(
            "settings.x11ServerPrimary",
            settings_preference_toggle_row(
                palette,
                self.content_width,
                t!("settings.x11ServerPrimary"),
                Some(t!("settings.x11ServerPrimaryDesc").into()),
                settings_switch_with_enabled(
                    palette,
                    "x11-primary",
                    options.primary,
                    options.clipboard,
                    cx.listener(|this, _, _, cx| {
                        this.with_app(cx, |app, cx| {
                            app.settings.toggle_x11_primary();
                            app.save_terminal_settings(cx);
                            cx.notify();
                        });
                    }),
                ),
            )
            .into_any_element(),
            cx,
        ));

        rows = rows.child(settings_search_item(
            "settings.x11ServerOpenGl",
            settings_preference_toggle_row(
                palette,
                self.content_width,
                t!("settings.x11ServerOpenGl"),
                Some(t!("settings.x11ServerOpenGlDesc").into()),
                settings_switch_with_enabled(
                    palette,
                    "x11-opengl",
                    options.native_opengl,
                    true,
                    cx.listener(|this, _, _, cx| {
                        this.with_app(cx, |app, cx| {
                            app.settings.toggle_x11_opengl();
                            app.save_terminal_settings(cx);
                            cx.notify();
                        });
                    }),
                ),
            )
            .into_any_element(),
            cx,
        ));

        let mut dpi_values = vec![0, 96, 120, 144, 168, 192];
        if !dpi_values.contains(&options.dpi) {
            dpi_values.push(options.dpi);
        }
        let dpi = self.settings_select_control(
            "settings.terminal.x11-dpi",
            dpi_values
                .into_iter()
                .map(|dpi| {
                    ZzClawSelectOption::new(
                        dpi.to_string(),
                        if dpi == 0 {
                            t!("settings.x11ServerDpiAuto").to_string()
                        } else {
                            dpi.to_string()
                        },
                    )
                })
                .collect(),
            options.dpi.to_string(),
            false,
            cx,
        );
        page.child(
            rows.child(settings_search_item(
                "settings.x11ServerDpi",
                settings_preference_row(
                    palette,
                    self.content_width,
                    t!("settings.x11ServerDpi"),
                    Some(t!("settings.x11ServerDpiDesc").into()),
                    dpi,
                )
                .into_any_element(),
                cx,
            )),
        )
        .child(arguments_row(
            palette,
            "x11-next",
            t!("settings.x11ServerNextArgs").to_string(),
            options.arguments().join(" "),
        ))
        .child(t!("settings.x11ServerArgsPlaceholder"))
    }
}
fn arguments_row(
    palette: ThemePalette,
    id: &'static str,
    label: String,
    arguments: String,
) -> impl IntoElement {
    let copy = arguments.clone();
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(zzclawterm_ui::typography::UI_CAPTION_REMS)
                        .text_color(rgb(palette.text_muted))
                        .child(label),
                )
                .child(
                    ZzClawButton::new(id, t!("settings.x11ServerCopyArgs")).on_click(
                        move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))
                        },
                    ),
                ),
        )
        .child(
            div()
                .w_full()
                .text_size(zzclawterm_ui::typography::UI_CAPTION_REMS)
                .text_color(rgb(palette.text_muted))
                .child(arguments),
        )
}
