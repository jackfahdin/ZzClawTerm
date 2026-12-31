use gpui::{AppContext as _, Entity, TestAppContext};
use zzclawterm_core::{AppRuntime, PreviewCategory, RuntimeMode};
use zzclawterm_files::remote_file::RemoteTextGeneration;

use super::RemoteFilePreviewWindow;
use crate::entities::{OverlayStore, StartupRestoreStore, UiStoreHandles};
use crate::features::{ZzClawTermApp, view_widgets::ChildWindowSpec};
use crate::models::{PreviewContent, PreviewViewport, TransferPreviewState};
use crate::test_support::{TestAppCleanup, TestConfigDir};

fn test_app(cx: &mut TestAppContext, root: &std::path::Path) -> Entity<ZzClawTermApp> {
    let runtime = AppRuntime::from_parts_for_test(
        RuntimeMode::Portable,
        root.to_path_buf(),
        root.join("config"),
        root.join("logs"),
        root.join("cache"),
        None,
    );
    let stores = UiStoreHandles {
        startup_restore: cx.new(|_| StartupRestoreStore::default()),
        overlays: cx.new(|_| OverlayStore::default()),
    };
    cx.new(|cx| ZzClawTermApp::new(runtime, stores, cx))
}

fn tab(id: &str, source: &str) -> TransferPreviewState {
    TransferPreviewState {
        text_encoding: Default::default(),
        id: id.into(),
        session_id: None,
        remote_path: format!("/{id}.md"),
        raw_path_token: None,
        name: format!("{id}.md"),
        size: None,
        modified_at: None,
        category: PreviewCategory::Markdown,
        generation: RemoteTextGeneration::next(),
        content: PreviewContent::Markdown(source.into()),
        viewport: PreviewViewport::default(),
    }
}

#[test]
fn markdown_preview_notifications_preserve_selection_but_tab_switches_retire_it() {
    let directory = TestConfigDir::new("zzclawterm-markdown-preview-window");
    let mut cx = TestAppContext::single();
    let _cleanup = TestAppCleanup::new(&cx);
    cx.update(zzclawterm_ui::init_components);
    let app = test_app(&mut cx, directory.path());
    app.update(&mut cx, |app, cx| {
        app.transfer
            .open_preview_tab(tab("first", "# Shared content"));
        cx.notify();
    });
    let view = cx.new(|cx| {
        RemoteFilePreviewWindow::new(
            app.clone(),
            ChildWindowSpec::document("Preview".into(), 640., 480.).chrome(),
            cx,
        )
    });
    cx.run_until_parked();
    let first = view.read_with(&cx, |view, _| {
        view.markdown_preview.as_ref().unwrap().text.clone()
    });
    cx.update(|cx| first.select_all(cx));
    app.update(&mut cx, |_, cx| cx.notify());
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(first.selected_text(cx), "Shared content"));

    // Equal contents still represent different documents and must not share a selection.
    app.update(&mut cx, |app, cx| {
        app.transfer
            .open_preview_tab(tab("second", "# Shared content"));
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(first.selected_text(cx), "");
        let preview = view.read(cx).markdown_preview.as_ref().unwrap();
        assert_eq!(preview.tab_id, "second");
        assert!(preview.text.matches_source("# Shared content"));
        assert_eq!(preview.text.selected_text(cx), "");
    });
    app.update(&mut cx, |app, cx| {
        app.transfer.activate_preview_tab("first");
        cx.notify();
    });
    cx.run_until_parked();
    view.read_with(&cx, |view, cx| {
        let preview = view.markdown_preview.as_ref().unwrap();
        assert_eq!(preview.tab_id, "first");
        assert_eq!(preview.text.selected_text(cx), "");
    });
    app.update(&mut cx, |app, cx| {
        let mut plain = tab("plain", "");
        plain.content = PreviewContent::Text("plain".into());
        app.transfer.open_preview_tab(plain);
        cx.notify();
    });
    cx.run_until_parked();
    view.read_with(&cx, |view, _| assert!(view.markdown_preview.is_none()));
}

#[test]
fn markdown_window_follows_current_load_and_ignores_stale_worker_results() {
    use crate::models::{
        TransferJobEvent, TransferJobKind, TransferJobOutput, TransferJobResult, TransferJobState,
        TransferJobStatus,
    };
    let directory = TestConfigDir::new("zzclawterm-preview-drain");
    let mut cx = TestAppContext::single();
    let _cleanup = TestAppCleanup::new(&cx);
    cx.update(zzclawterm_ui::init_components);
    let app = test_app(&mut cx, directory.path());
    let mut loading = tab("readme", "");
    loading.content = PreviewContent::Loading;
    let stale = loading.generation;
    let current = app.update(&mut cx, |app, _| {
        app.transfer.open_preview_tab(loading);
        app.transfer.begin_preview_tab_reload("readme").unwrap()
    });
    let view_app = app.clone();
    let (view, vcx) = cx.add_window_view(move |_, cx| {
        RemoteFilePreviewWindow::new(
            view_app,
            ChildWindowSpec::document("Preview".into(), 640., 480.).chrome(),
            cx,
        )
    });
    vcx.run_until_parked();
    let sender = vcx.update(|_, cx| {
        app.update(cx, |app, cx| {
            app.start_transfer_event_drain(cx);
            app.transfer.transfer_event_sender()
        })
    });
    vcx.run_until_parked();
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    let _watch = vcx.update(|_, cx| {
        let count = count.clone();
        cx.observe(&app, move |_, _| count.set(count.get() + 1))
    });
    for (id, generation, failed) in [
        ("old", Some(stale), false),
        ("old-error", Some(stale), true),
        ("current", Some(current), false),
        ("reload-error", None, true),
    ] {
        let generation = vcx.update(|_, cx| {
            app.update(cx, |app, _| {
                let generation = generation
                    .unwrap_or_else(|| app.transfer.begin_preview_tab_reload("readme").unwrap());
                app.transfer.enqueue_transfer_job(TransferJobState {
                    source_type: None,
                    id: id.into(),
                    session_id: None,
                    kind: TransferJobKind::LoadPreview {
                        remote_path: "/readme.md".into(),
                        tab_id: "readme".into(),
                        generation,
                    },
                    status: TransferJobStatus::Running,
                    detail: String::new(),
                    created_at_ms: 0,
                    display_name: String::new(),
                    entries: Vec::new(),
                    summary: None,
                    progress: None,
                    control: None,
                    speed: Default::default(),
                });
                generation
            })
        });
        let result = if failed {
            Err("worker error".into())
        } else {
            Ok(TransferJobOutput::PreviewLoaded {
                tab_id: "readme".into(),
                remote_path: "/readme.md".into(),
                generation,
                content: PreviewContent::Markdown("# Document".into()),
                format: None,
            })
        };
        sender
            .unbounded_send(TransferJobResult {
                id: id.into(),
                event: TransferJobEvent::Finished(result),
            })
            .unwrap();
        vcx.run_until_parked();
        vcx.read(|cx| {
            let preview = view.read(cx).markdown_preview.as_ref();
            let content = &app.read(cx).transfer.active_preview_tab().unwrap().content;
            if generation == stale {
                assert_eq!(count.get(), 0);
                assert!(matches!(content, PreviewContent::Loading));
                assert!(preview.is_none());
            } else if failed {
                assert_eq!(count.get(), 2);
                assert!(matches!(content, PreviewContent::Error(err) if err == "worker error"));
                assert!(preview.is_none());
            } else {
                assert_eq!(count.get(), 1);
                assert!(preview.unwrap().text.matches_source("# Document"));
            }
        });
    }
}

#[test]
fn preview_reopens_in_one_request_after_window_removal() {
    let directory = TestConfigDir::new("zzclawterm-preview-reopen");
    let mut cx = TestAppContext::single();
    let _cleanup = TestAppCleanup::new(&cx);
    cx.update(zzclawterm_ui::init_components);
    let app = test_app(&mut cx, directory.path());
    let open = |cx: &mut TestAppContext| {
        app.update(cx, |app, cx| {
            if !app.transfer.preview_has_workspace() {
                app.transfer.open_preview_tab(tab("first", "Preview"));
            }
            app.open_remote_file_preview_window(cx);
        });
        cx.run_until_parked();
        app.read_with(cx, |app, _| app.transfer.preview_window().unwrap())
    };
    let first = open(&mut cx);
    assert_eq!(first, open(&mut cx));
    cx.update(|cx| {
        first
            .update(cx, |_, window, _| window.remove_window())
            .unwrap()
    });
    let second = open(&mut cx);
    assert_ne!(first, second);
    app.update(&mut cx, |app, cx| {
        app.close_transfer_preview_tab("first", cx)
    });
    cx.run_until_parked();
    assert_ne!(second, open(&mut cx));
}
