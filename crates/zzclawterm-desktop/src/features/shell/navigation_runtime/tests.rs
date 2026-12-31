use gpui::{AppContext as _, EmptyView, Entity, TestAppContext, VisualTestContext, px, size};
use zzclawterm_core::{
    AiModelConfigItem, AiModelSource, AiProviderKind, AppRuntime, RuntimeMode, WorkspaceId,
    test_support::TestTempDir,
};

use crate::app_shell::{AppShellStartup, DesktopController, DesktopControllerGlobal};
use crate::features::ZzClawTermApp;
use crate::features::test_support::app_with_visible_local_session;
use crate::models::{NavItem, PanelOpenMode, PanelSide, SettingsTab, WorkspaceTabId};
use crate::shortcuts::rebuild_keymap;
use crate::test_support::TestAppCleanup;

fn with_two_workspaces(
    test: impl FnOnce(&Entity<ZzClawTermApp>, &Entity<ZzClawTermApp>, &mut TestAppContext),
) {
    let root = TestTempDir::new("zzclawterm-settings-navigation-controller");
    let first_root = TestTempDir::new("zzclawterm-settings-navigation-first");
    let second_root = TestTempDir::new("zzclawterm-settings-navigation-second");
    let mut cx = TestAppContext::single();
    let _cleanup = TestAppCleanup::new(&cx);
    let runtime = AppRuntime::from_parts_for_test(
        RuntimeMode::Portable,
        root.path().into(),
        root.join("config"),
        root.join("logs"),
        root.join("cache"),
        None,
    );
    let startup = AppShellStartup::prepare(&runtime);
    let controller = cx.new(|cx| DesktopController::new(runtime, startup, cx));
    cx.update(|cx| cx.set_global(DesktopControllerGlobal(controller.clone())));
    let owner = app_with_visible_local_session(&mut cx, first_root.path(), "first");
    let other = app_with_visible_local_session(&mut cx, second_root.path(), "second");
    let mut shells = Vec::new();
    for app in [&owner, &other] {
        let id = WorkspaceId::new();
        let handle = cx.open_window(size(px(800.), px(600.)), |_, _| EmptyView);
        let shell = controller.update(&mut cx, |controller, cx| {
            controller.register_tab_drag_test_workspace(id, app.clone(), handle.into(), cx)
        });
        app.update(&mut cx, |app, _| {
            app.set_workspace_identity(id, 0);
            app.set_desktop_controller(controller.downgrade());
        });
        shells.push(shell);
    }
    test(&owner, &other, &mut cx);
    drop(shells);
    cx.run_until_parked();
}

#[test]
fn cross_window_settings_request_reveals_existing_tab_without_replacing_its_draft() {
    with_two_workspaces(|owner, other, cx| {
        let scrollback = owner.update(cx, |app, cx| {
            app.open_settings_page(Some(SettingsTab::Security), cx);
            let scrollback = app.settings.summary().terminal_scrollback_lines + 1;
            app.set_terminal_scrollback_lines(scrollback, cx);
            app.activate_workspace_tab("first", cx);
            assert_eq!(app.active_workspace_tab().as_deref(), Some("first"));
            scrollback
        });
        other.update(cx, |app, cx| app.open_page(NavItem::Settings, cx));
        cx.run_until_parked();
        cx.read(|cx| {
            let owner = owner.read(cx);
            assert_eq!(
                owner.active_workspace_tab(),
                Some(WorkspaceTabId::settings_key())
            );
            assert_eq!(owner.shell.settings_active_tab(), SettingsTab::Security);
            assert_eq!(
                owner.settings.summary().terminal_scrollback_lines,
                scrollback
            );
            assert!(owner.settings_draft_dirty());
            assert!(!other.read(cx).settings.has_settings_draft());
            assert!(!other.read(cx).settings_tab_is_open());
        });
    });
}

#[test]
fn settings_shortcuts_forward_the_target_page_to_the_existing_editor() {
    with_two_workspaces(|owner, other, cx| {
        owner.update(cx, |app, cx| {
            app.open_settings_page(Some(SettingsTab::AiModels), cx);
            app.activate_workspace_tab("first", cx);
        });
        other.update(cx, |app, cx| app.open_security_settings_from_prompt(cx));
        cx.run_until_parked();
        cx.read(|cx| {
            assert_eq!(
                owner.read(cx).shell.settings_active_tab(),
                SettingsTab::Security
            );
            assert_eq!(
                owner.read(cx).active_workspace_tab(),
                Some(WorkspaceTabId::settings_key())
            );
            assert!(!other.read(cx).settings.has_settings_draft());
        });
        other.update(cx, |app, cx| {
            app.open_settings_page(Some(SettingsTab::TerminalGeneral), cx);
        });
        cx.run_until_parked();
        cx.read(|cx| {
            assert_eq!(
                owner.read(cx).shell.settings_active_tab(),
                SettingsTab::TerminalGeneral
            );
            assert!(!other.read(cx).settings_tab_is_open());
        });
    });
}

#[test]
fn deferred_settings_activation_does_not_reopen_a_released_editor() {
    with_two_workspaces(|owner, other, cx| {
        owner.update(cx, |app, cx| app.open_page(NavItem::Settings, cx));
        cx.update(|cx| {
            other.update(cx, |app, cx| app.open_page(NavItem::Settings, cx));
            owner.update(cx, |app, cx| app.cancel_settings(cx));
            other.update(cx, |app, cx| {
                app.open_settings_page(Some(SettingsTab::Security), cx);
            });
        });
        cx.run_until_parked();
        cx.read(|cx| {
            assert!(!owner.read(cx).settings.has_settings_draft());
            assert!(!owner.read(cx).settings_tab_is_open());
            assert_eq!(
                owner.read(cx).active_workspace_tab().as_deref(),
                Some("first")
            );
            assert!(other.read(cx).settings.has_settings_draft());
            assert_eq!(
                other.read(cx).active_workspace_tab(),
                Some(WorkspaceTabId::settings_key())
            );
            assert_eq!(
                other.read(cx).shell.settings_active_tab(),
                SettingsTab::Security
            );
        });
    });
}

fn with_ai_window(width: f32, test: impl FnOnce(&Entity<ZzClawTermApp>, &mut VisualTestContext)) {
    let root = TestTempDir::new("zzclawterm-ai-panel-toggle");
    let mut cx = TestAppContext::single();
    let _cleanup = TestAppCleanup::new(&cx);
    let app = app_with_visible_local_session(&mut cx, root.path(), "local");
    app.update(&mut cx, |app, cx| {
        app.sync_component_theme(cx);
        let mut settings = app.ai.settings_config_cloned();
        settings.enabled = true;
        settings.models = vec![AiModelConfigItem {
            id: "fixture".into(),
            name: "Fixture model".into(),
            backend: Default::default(),
            provider_kind: Some(AiProviderKind::OpenaiCompatible),
            credential_id: None,
            enabled: true,
            source: AiModelSource::Manual,
            last_seen_at: None,
            supported_reasoning_efforts: None,
        }];
        settings.default_model_id = Some("fixture".into());
        app.ai.replace_settings_config(settings, false);
        app.flush_ai_panel_snapshot(cx);
        app.shell.panels.open_mode = PanelOpenMode::Docked;
        app.shell.panels.multi_open = false;
        app.shell.panels.active_right = None;
        app.shell.panels.right_collapsed = true;
        rebuild_keymap(&Default::default(), cx);
    });
    let view = app.clone();
    let (_, cx) =
        cx.add_window_view(move |window, cx| zzclawterm_ui::zzclaw_root(view, window, cx));
    cx.simulate_resize(size(px(width), px(800.)));
    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.shell.set_viewport_size_for_test((width, 800.));
            app.shell
                .remember_main_window(window.window_handle().downcast().unwrap());
            app.ensure_shortcut_interceptor(cx);
            app.focus_active_workspace_surface(window, cx);
            cx.notify();
        });
    });
    draw_ai_window(cx);
    test(&app, cx);
}

fn draw_ai_window(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.run_until_parked();
}

fn press_open_chat(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-alt-i"
    } else {
        "ctrl-alt-i"
    });
    draw_ai_window(cx);
}

#[test]
fn open_chat_hotkey_focuses_the_prompt_and_preserves_the_draft_across_toggles() {
    with_ai_window(1200., |app, cx| {
        press_open_chat(cx);
        cx.update(|window, cx| {
            let app = app.read(cx);
            assert!(app.panel_is_rendered(NavItem::AiAssistant));
            let prompt = app.existing_text_input("ai.chat.prompt").unwrap();
            assert!(
                prompt
                    .read(cx)
                    .component_focus_handle(cx)
                    .is_focused(window)
            );
        });
        cx.simulate_input("draft");
        draw_ai_window(cx);
        press_open_chat(cx);
        cx.update(|window, cx| {
            let app = app.read(cx);
            assert!(!app.panel_is_rendered(NavItem::AiAssistant));
            assert!(app.shell.panels.right_collapsed);
            assert!(app.terminal.input_focus().is_focused(window));
        });
        press_open_chat(cx);
        cx.simulate_input(" continued");
        draw_ai_window(cx);
        cx.read(|cx| assert_eq!(app.read(cx).ai.chat_prompt_draft(), "draft continued"));
    });
}

#[test]
fn closing_ai_dismisses_history_and_restores_the_underlying_panel_stack() {
    with_ai_window(1200., |app, cx| {
        app.update(cx, |app, _| {
            app.shell.panels.multi_open = true;
            app.shell.panels.right_open = vec![NavItem::Stats.persistence_id().to_owned()];
            app.shell.panels.active_right = Some(NavItem::Stats);
            app.shell.panels.right_collapsed = false;
        });
        press_open_chat(cx);
        cx.update(|window, cx| {
            app.update(cx, |app, cx| {
                assert!(!app.panel_is_rendered(NavItem::Stats));
                app.toggle_ai_history(window, cx);
                assert!(app.existing_text_input("ai.history-search").is_some());
            });
        });
        draw_ai_window(cx);
        cx.update(|window, cx| app.update(cx, |app, cx| app.toggle_ai_panel(window, cx)));
        draw_ai_window(cx);
        cx.update(|window, cx| {
            let app = app.read(cx);
            assert!(!app.ai.transient_menus_are_open());
            assert!(app.existing_text_input("ai.history-search").is_none());
            assert!(app.panel_is_rendered(NavItem::Stats));
            assert!(app.terminal.input_focus().is_focused(window));
        });
        app.update(cx, |app, cx| {
            app.shell.panels.right_open.clear();
            app.shell.panels.active_right = Some(NavItem::AiAssistant);
            app.shell.panels.right_collapsed = true;
            app.open_or_toggle_panel(NavItem::AiAssistant, cx);
            assert!(app.panel_is_rendered(NavItem::AiAssistant));
        });
        press_open_chat(cx);
        cx.read(|cx| {
            let app = app.read(cx);
            assert!(app.shell.panels.right_collapsed);
            assert_eq!(app.shell.panels.active_right, None);
        });
    });
}

#[test]
fn open_chat_hides_only_its_floating_panel_even_when_pinned_in_workspace_focus() {
    with_ai_window(1200., |app, cx| {
        app.update(cx, |app, cx| {
            app.set_panel_open_mode(PanelOpenMode::Floating, cx);
            app.shell
                .panels
                .set_floating_panel(PanelSide::Left, Some(NavItem::Connections));
        });
        press_open_chat(cx);
        cx.read(|cx| assert!(app.read(cx).panel_is_rendered(NavItem::AiAssistant)));
        press_open_chat(cx);
        cx.read(|cx| {
            let app = app.read(cx);
            assert!(!app.panel_is_rendered(NavItem::AiAssistant));
            assert_eq!(
                app.shell.floating_panel(PanelSide::Left),
                Some(NavItem::Connections)
            );
        });
        app.update(cx, |app, cx| app.toggle_workspace_focus(cx));
        press_open_chat(cx);
        app.update(cx, |app, cx| {
            let side = app.panel_side_for_item(NavItem::AiAssistant).unwrap();
            app.toggle_workspace_focus_panel_pin(side, cx);
            assert!(app.workspace_focus_panel_pinned(side));
            assert!(app.panel_is_rendered(NavItem::AiAssistant));
        });
        press_open_chat(cx);
        cx.update(|window, cx| {
            let app = app.read(cx);
            assert!(!app.panel_is_rendered(NavItem::AiAssistant));
            assert!(app.terminal.input_focus().is_focused(window));
        });
    });
}

#[cfg(not(target_os = "macos"))]
#[test]
fn open_chat_reveals_the_drawer_when_ai_is_active_but_off_screen() {
    with_ai_window(640., |app, cx| {
        app.update(cx, |app, _| {
            app.shell.panels.active_right = Some(NavItem::AiAssistant);
            app.shell.panels.right_collapsed = false;
            app.shell.panels.mobile_right_open = false;
            assert!(!app.panel_is_rendered(NavItem::AiAssistant));
        });
        press_open_chat(cx);
        cx.read(|cx| {
            let app = app.read(cx);
            assert!(app.shell.mobile_right_panel_open());
            assert!(app.panel_is_rendered(NavItem::AiAssistant));
        });
        press_open_chat(cx);
        cx.update(|window, cx| {
            let app = app.read(cx);
            assert!(!app.shell.mobile_right_panel_open());
            assert!(!app.panel_is_rendered(NavItem::AiAssistant));
            assert!(app.terminal.input_focus().is_focused(window));
        });
    });
}
