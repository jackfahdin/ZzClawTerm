use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div, px,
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
