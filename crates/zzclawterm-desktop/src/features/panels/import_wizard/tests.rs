use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px,
};
use zzclawterm_core::session_import::credential_plan::plan_credentials;
use zzclawterm_core::session_import::dedupe::{ImportCatalog, plan_import};
use zzclawterm_core::test_support::TestTempDir;
use zzclawterm_core::{SavedPassword, SshKey, prepare_ssh_config_import};
use zzclawterm_store::{
    ImportCommitReport, ImportOutcome, ImportOutcomeResult, ImportOutcomeTarget,
};

use crate::features::ZzClawTermApp;
use crate::features::connections::state::import_wizard::WizardStep;
use crate::features::test_support::app_with_visible_local_session;
use crate::models::ConnectionImportSource;

struct Host(Entity<ZzClawTermApp>);

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = self
            .0
            .update(cx, |app, cx| app.import_wizard_surface(window, cx));
        div().w(px(720.)).h(px(480.)).child(body)
    }
}

#[gpui::test]
fn choosing_backup_keeps_record_import_open_until_restore_is_explicit(cx: &mut TestAppContext) {
    let root = TestTempDir::new("zzclawterm-import-wizard-restore");
    let app = app_with_visible_local_session(cx, root.path(), "fixture");
    cx.update_entity(&app, |app, cx| app.sync_component_theme(cx));
    let main = cx.add_window(|window, cx| {
        let view = cx.new(|_| gpui::Empty);
        zzclawterm_ui::zzclaw_root(view, window, cx)
    });
    main.update(cx, |_, window, cx| {
        app.update(cx, |app, cx| {
            app.shell.remember_main_window(main);
            app.open_session_import_wizard(window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    let child = app.read_with(cx, |app, _| {
        app.connection_state.import_wizard_window_handle().unwrap()
    });
    let mut wizard = VisualTestContext::from_window(child.into(), cx);
    let draw = |vcx: &mut VisualTestContext| {
        vcx.run_until_parked();
        vcx.update(|window, cx| {
            window.refresh();
            _ = window.draw(cx);
        });
    };
    draw(&mut wizard);
    assert!(
        wizard
            .debug_bounds("import-wizard.backup-restore")
            .is_none()
    );
    let tile = wizard.debug_bounds("import-wizard-source-backup").unwrap();
    wizard.simulate_click(tile.center(), Default::default());
    draw(&mut wizard);
    app.read_with(cx, |app, _| {
        let draft = &app.connection_state.import_wizard().unwrap().draft;
        assert_eq!(draft.source, Some(ConnectionImportSource::ZzClawTermBackup));
        assert!(
            app.existing_text_input("import-wizard.master-password")
                .is_some()
        );
        assert!(!app.settings.config_path_prompt_active());
    });
    let restore = wizard.debug_bounds("import-wizard.backup-restore").unwrap();
    wizard.simulate_click(restore.center(), Default::default());
    cx.run_until_parked();
    app.read_with(cx, |app, _| {
        assert!(app.connection_state.import_wizard().is_none());
        assert!(
            app.existing_text_input("import-wizard.master-password")
                .is_none()
        );
        assert!(app.settings.config_path_prompt_active());
        assert!(!app.settings.snapshot_password_prompt_active());
    });
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    app.read_with(cx, |app, _| {
        assert!(!app.settings.config_path_prompt_active())
    });
}

#[gpui::test]
fn five_steps_keep_distinct_table_states_and_release_them_on_close(cx: &mut TestAppContext) {
    let root = TestTempDir::new("zzclawterm-import-wizard-ui");
    std::fs::create_dir_all(root.path()).unwrap();
    let config = root.join("config-fixture");
    std::fs::write(
        &config,
        "Host web\n  HostName web.example.test\n  User deploy\n",
    )
    .unwrap();
    let mut prepared = prepare_ssh_config_import(&config).unwrap();
    prepared.passwords.push(SavedPassword {
        id: "id-1".into(),
        sort_order: 0,
        name: "work".into(),
        username: "deploy".into(),
        password: None,
        has_password: false,
    });
    prepared.ssh_keys.push(SshKey {
        id: "key".into(),
        name: "team".into(),
        sort_order: 0,
        key: None,
        cert: None,
        passphrase: None,
        key_file_path: None,
        cert_file_path: None,
        has_key_data: false,
        has_cert_data: false,
    });

    let app = app_with_visible_local_session(cx, root.path(), "fixture");
    cx.update_entity(&app, |app, cx| {
        app.sync_component_theme(cx);
        assert!(app.connection_state.begin_import_wizard());
        app.connection_state
            .import_wizard_mut()
            .unwrap()
            .select_source(ConnectionImportSource::WindTerm);
    });
    let handle = app.clone();
    let (_, vcx) = cx.add_window_view(move |_, _| Host(handle));
    vcx.update(|window, cx| {
        _ = window.draw(cx);
        let catalog = ImportCatalog::empty();
        let plan = plan_import(&prepared, &catalog);
        let credentials = plan_credentials(&prepared, &catalog);
        app.update(cx, |app, _| {
            app.connection_state
                .import_wizard_mut()
                .unwrap()
                .attach_parsed(
                    prepared,
                    plan,
                    credentials,
                    catalog.fingerprint(),
                    vec![],
                    None,
                    0,
                );
        });
        for step in [
            WizardStep::Sessions,
            WizardStep::Accounts,
            WizardStep::Credentials,
            WizardStep::Result,
        ] {
            window.refresh();
            _ = window.draw(cx);
            app.update(cx, |app, _| {
                let state = app.connection_state.import_wizard_mut().unwrap();
                assert_eq!(state.step, step);
                if step != WizardStep::Result {
                    assert!(state.advance());
                } else {
                    state.begin_commit();
                    state.finish(ImportCommitReport {
                        outcomes: vec![ImportOutcome {
                            target: ImportOutcomeTarget::Connection,
                            index: 0,
                            name: "web".into(),
                            result: ImportOutcomeResult::Created { id: "test".into() },
                        }],
                        ..Default::default()
                    });
                }
            });
        }
        window.refresh();
        _ = window.draw(cx);
        app.update(cx, |app, cx| {
            let tables = &app.connection_state.import_tables;
            assert!(tables.session.is_some() && tables.result.is_some());
            assert_ne!(
                tables.account.as_ref().unwrap().entity_id(),
                tables.credential.as_ref().unwrap().entity_id()
            );
            assert!(app.discard_import_wizard(cx));
            assert!(app.connection_state.import_wizard().is_none());
            let tables = &app.connection_state.import_tables;
            assert!(
                tables.session.is_none()
                    && tables.result.is_none()
                    && tables.account.is_none()
                    && tables.credential.is_none()
            );
        });
    });
}
