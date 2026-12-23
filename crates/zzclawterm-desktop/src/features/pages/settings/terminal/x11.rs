mod managed;

use super::super::{
    settings_input_control, settings_preference_row, settings_preference_rows,
    settings_preference_section,
};
use crate::features::pages::settings::global_search::item as settings_search_item;
use crate::features::pages::settings::panel::SettingsPanel;
use gpui::{Context, Div, div, prelude::*};
use rust_i18n::t;
use zzclawterm_core::plugins::native::NativeComponentId;
use zzclawterm_ui::ZzClawSelectOption;

pub(in crate::features::pages::settings) const MODE_DESCRIPTION: &str =
    if cfg!(all(windows, target_arch = "x86_64")) {
        "x11.autoDescription"
    } else if cfg!(target_os = "macos") {
        "x11.macDescription"
    } else if cfg!(target_os = "linux") {
        "x11.linuxDescription"
    } else {
        "settings.x11ServerSystemProvided"
    };

impl SettingsPanel {
    pub(in crate::features) fn terminal_x11_settings_section(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Div {
        self.x11_page(NativeComponentId::X11.supported(), cx)
    }

    fn x11_page(&mut self, managed: bool, cx: &mut Context<Self>) -> Div {
        let palette = self.theme_palette();
        let mode = self.settings.summary().x11_mode.for_host();
        let mut modes = vec![ZzClawSelectOption::new("auto", t!("x11.auto"))];
        if managed {
            modes.push(ZzClawSelectOption::new("managed", t!("x11.managed")));
        }
        modes.push(ZzClawSelectOption::new("external", t!("x11.external")));
        if managed {
            return self.managed_x11_page(modes, cx);
        }
        let rows = settings_preference_rows(palette)
            .child(settings_search_item(
                "x11.mode",
                settings_preference_row(
                    palette,
                    self.content_width,
                    t!("x11.mode"),
                    Some(t!(MODE_DESCRIPTION).into()),
                    self.settings_choice_control(
                        "settings.terminal.x11-mode",
                        modes,
                        mode.as_str(),
                        cx,
                    ),
                ),
                cx,
            ))
            .child(settings_search_item(
                "settings.x11Display",
                settings_preference_row(
                    palette,
                    self.content_width,
                    t!("settings.x11Display"),
                    Some(t!("settings.x11DisplayDesc").into()),
                    settings_input_control(
                        self.existing_text_input_box("settings.terminal.x11-display", false),
                    ),
                ),
                cx,
            ));
        div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_6()
            .child(settings_search_item(
                "settings.x11",
                settings_preference_section(palette, Some(t!("x11.localDisplay")), None, rows),
                cx,
            ))
    }
}

#[cfg(test)]
mod tests {
    use crate::features::pages::settings::panel::SettingsPanel;
    use crate::models::{NavItem, SettingsTab};
    use crate::test_support::{TestAppCleanup, TestConfigDir};
    use gpui::{Context, Entity, IntoElement, Render, TestAppContext, Window, div, prelude::*, px};
    use zzclawterm_core::x11::X11Endpoint;
    use zzclawterm_x11::manager::ServerStatus;

    // Exercise the managed layout without starting a platform helper.
    struct ManagedPage(Entity<SettingsPanel>, f32);

    impl Render for ManagedPage {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let page = self.0.update(cx, |panel, cx| {
                panel.content_width = self.1;
                panel.search.page = SettingsTab::X11;
                panel.x11_page(true, cx)
            });
            div().w(px(self.1)).child(page)
        }
    }

    #[gpui::test]
    fn managed_x11_preview_shows_only_effective_changes_and_fits_a_narrow_pane(
        cx: &mut TestAppContext,
    ) {
        let dir = TestConfigDir::new("zzclawterm-x11-managed-settings");
        let _cleanup = TestAppCleanup::new(cx);
        let app =
            crate::features::test_support::app_with_visible_local_session(cx, dir.path(), "x11");
        let panel = app.update(cx, |app, cx| {
            app.sync_component_theme(cx);
            app.open_page(NavItem::Settings, cx);
            app.focus_settings_tab(SettingsTab::X11, cx);
            app.flush_settings_panel_snapshots(cx);
            app.settings_panel.clone()
        });
        let mut active = panel.update(cx, |panel, _| panel.settings.summary().x11_launch_options());
        active.executable =
            Some(format!("C:/Program Files/{}/vcxsrv.exe", "folder/".repeat(15)).into());
        panel.update(cx, |panel, _| {
            panel.x11_saved_options = Some(active.clone());
            panel.x11_status = ServerStatus::Running {
                endpoint: X11Endpoint::Tcp {
                    host: "127.0.0.1".into(),
                    port: 6003,
                },
                options: active,
                channels: 2,
            };
        });
        let (view, cx) = cx.add_window_view(|_, _| ManagedPage(panel.clone(), 340.));
        cx.simulate_resize(gpui::size(px(400.), px(2000.)));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("x11-active").is_some());
        assert!(cx.debug_bounds("x11-next").is_none());
        panel.update(cx, |panel, _| {
            let ServerStatus::Running { options, .. } = &mut panel.x11_status else {
                unreachable!()
            };
            options.dpi = 144;
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        for width in [340., 960.] {
            view.update(cx, |view, cx| {
                view.1 = width;
                cx.notify();
            });
            cx.simulate_resize(gpui::size(px(width), px(2000.)));
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let icon = cx.debug_bounds("x11-status-icon").unwrap();
            assert_eq!(icon.center().x, px(width / 2.));
            let mut bottom = icon.bottom();
            for id in [
                "settings.terminal.x11-display",
                "settings-anchor-X11-settings.x11ServerEnabled",
                "x11-active",
                "x11-next",
                "settings-anchor-X11-settings.x11ServerPath",
                "settings-anchor-X11-settings.x11ServerTrayIcon",
                "settings-anchor-X11-x11.clipboard",
                "settings-anchor-X11-settings.x11ServerPrimary",
                "settings-anchor-X11-settings.x11ServerOpenGl",
                "settings-anchor-X11-settings.x11ServerDpi",
            ] {
                let bounds = cx.debug_bounds(id).expect(id);
                assert!(
                    bounds.top() >= bottom
                        && bounds.left() >= px(0.)
                        && bounds.right() <= px(width),
                    "{id}: {bounds:?}, previous bottom {bottom:?}"
                );
                bottom = bounds.bottom();
            }
            let display = cx.debug_bounds("settings.terminal.x11-display").unwrap();
            let mode = cx.debug_bounds("settings-anchor-X11-x11.mode").unwrap();
            assert!(mode.right() <= px(width));
            assert!(display.size.width > px(100.));
            if width == 340. {
                assert!(mode.top() >= display.bottom());
            } else {
                assert!(mode.left() >= display.right());
            }
        }
        panel.update(cx, |panel, _| panel.x11_status = ServerStatus::Stopped);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("x11-active").is_none());
        assert!(cx.debug_bounds("x11-next").is_some());
    }
}
