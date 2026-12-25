use super::ConnectionFeatureState;
use crate::features::ZzClawTermApp;
use gpui::{AppContext as _, Context, EntityId, Subscription, Window};
use zzclawterm_connections_gpui::panel::{ConnectionRenameField, menus::ConnectionMenuSource};
use zzclawterm_store::{StoreDomain, store_mutation};
use zzclawterm_ui::{ZzClawInputEvent, ZzClawInputState};

pub(super) struct ConnectionRename {
    pub(super) view: ConnectionRenameField,
    source: ConnectionMenuSource,
    original: String,
    _subscription: Subscription,
}

impl ConnectionFeatureState {
    pub(in crate::features) fn sidebar_rename(&self) -> Option<&ConnectionRenameField> {
        self.rename
            .as_ref()
            .filter(|edit| edit.source == ConnectionMenuSource::Sidebar)
            .map(|edit| &edit.view)
    }

    pub(in crate::features) fn asset_rename(&self, id: &str) -> Option<&ConnectionRenameField> {
        self.rename
            .as_ref()
            .filter(|edit| edit.source == ConnectionMenuSource::Assets && edit.view.id == id)
            .map(|edit| &edit.view)
    }

    fn active_rename(&mut self, field: EntityId) -> Option<&mut ConnectionRename> {
        self.rename
            .as_mut()
            .filter(|edit| edit.view.field.entity_id() == field)
    }
}

impl ZzClawTermApp {
    pub(in crate::features) fn begin_connection_rename(
        &mut self,
        id: String,
        source: ConnectionMenuSource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(original) = self
            .connection_state
            .connection_by_id(&id)
            .map(|connection| connection.name.clone())
        else {
            self.shell
                .set_operation(crate::features::shell::status::shell_status!(
                    "runtimeStatus.connectionIsNoLongerAvailable",
                    Attention
                ));
            cx.notify();
            return;
        };
        let field = cx.new(|cx| ZzClawInputState::new(cx, original.clone()));
        let subscription = cx.subscribe(&field, |app, field, event: &ZzClawInputEvent, cx| {
            app.handle_connection_rename(field.entity_id(), event, cx);
        });
        self.connection_state.rename = Some(ConnectionRename {
            view: ConnectionRenameField {
                id,
                field: field.clone(),
                invalid: false,
            },
            original,
            source,
            _subscription: subscription,
        });
        let app = cx.weak_entity();
        window.defer(cx, move |window, cx| {
            if let Some(app) = app.upgrade()
                && app
                    .read(cx)
                    .connection_state
                    .rename
                    .as_ref()
                    .is_some_and(|edit| edit.view.field == field)
            {
                field.update(cx, |state, cx| {
                    state.select_all_with_cursor_at_end(window, cx);
                });
            }
        });
        self.defer_connection_panel_snapshot_flush(cx);
        cx.notify();
    }

    pub(in crate::features) fn cancel_connection_rename(
        &mut self,
        field: EntityId,
        cx: &mut Context<Self>,
    ) {
        if self.connection_state.active_rename(field).is_some() {
            self.connection_state.rename = None;
            self.defer_connection_panel_snapshot_flush(cx);
            cx.notify();
        }
    }

    fn handle_connection_rename(
        &mut self,
        field: EntityId,
        event: &ZzClawInputEvent,
        cx: &mut Context<Self>,
    ) {
        let Some(edit) = self.connection_state.active_rename(field) else {
            return;
        };
        let text = match event {
            ZzClawInputEvent::Changed(text) => {
                let invalid = text.trim().is_empty();
                if invalid != edit.view.invalid {
                    edit.view.invalid = invalid;
                    self.defer_connection_panel_snapshot_flush(cx);
                    cx.notify();
                }
                return;
            }
            ZzClawInputEvent::Submitted(text) if text.trim().is_empty() => {
                edit.view.invalid = true;
                self.defer_connection_panel_snapshot_flush(cx);
                cx.notify();
                return;
            }
            ZzClawInputEvent::Submitted(text) | ZzClawInputEvent::Blurred(text) => text,
        };
        let name = text.trim().to_string();
        let edit = self.connection_state.rename.take().expect("active rename");
        self.defer_connection_panel_snapshot_flush(cx);
        cx.notify();
        if name.is_empty() || name == edit.original {
            return;
        }
        let id = edit.view.id;
        let original = edit.original;
        self.submit_store_request(
            0,
            store_mutation(StoreDomain::Connections, move |store| {
                store.rename_connection(&id, &original, &name)?;
                store.load_sessions()
            }),
            |app, event, cx| {
                match event.outcome {
                    Ok(sessions) => app.apply_loaded_sessions(sessions, cx),
                    Err(error) => app.shell.set_error(error.to_string()),
                }
                cx.notify();
            },
            cx,
        );
    }
}
