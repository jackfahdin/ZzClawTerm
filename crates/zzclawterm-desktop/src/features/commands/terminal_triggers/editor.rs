use gpui::Context;
use rust_i18n::t;
use zzclawterm_core::terminal_macro::TerminalMacro;
use zzclawterm_core::terminal_macro::trigger::{
    TriggerAction, TriggerDocument, TriggerKey, TriggerMatchMode, TriggerScope,
};
use zzclawterm_store::{StoreDomain, store_mutation};

use crate::features::ZzClawTermApp;
use crate::features::commands::automation::AutomationPage;
use crate::features::commands::terminal_triggers::TriggerEditorState;

impl ZzClawTermApp {
    pub(in crate::features) fn new_terminal_trigger(&mut self, cx: &mut Context<Self>) {
        let trigger = TriggerDocument::new(
            "--More--".into(),
            TriggerAction::SendKey {
                key: TriggerKey::Space,
            },
        );
        let document = TerminalMacro::new_trigger(
            zzclawterm_core::uuid(),
            t!("trigger.untitled").into_owned(),
            trigger,
        );
        self.edit_terminal_trigger(document, None, cx);
    }

    pub(in crate::features) fn edit_terminal_trigger(
        &mut self,
        document: TerminalMacro,
        expected: Option<TerminalMacro>,
        cx: &mut Context<Self>,
    ) {
        self.request_automation_edit(document, expected, cx);
    }

    pub(in crate::features) fn edit_terminal_trigger_now(
        &mut self,
        document: TerminalMacro,
        expected: Option<TerminalMacro>,
        cx: &mut Context<Self>,
    ) {
        let Some(state) = TriggerEditorState::from_document(document, expected) else {
            return;
        };
        self.commands.triggers.status.clear();
        self.commands.macros.status.clear();
        self.commands.scripts.ui.status.clear();
        self.activate_terminal_macro_sync(cx);
        self.commands.triggers.editor = Some(state);
        self.open_automation_page(AutomationPage::TriggerEditor, cx);
    }

    pub(in crate::features) fn trigger_editor_is_dirty(&self) -> bool {
        self.commands
            .triggers
            .editor
            .as_ref()
            .is_some_and(TriggerEditorState::is_dirty)
    }

    pub(in crate::features) fn save_terminal_trigger(&mut self, cx: &mut Context<Self>) {
        self.commands.triggers.status.clear();
        if self.commands.macros.busy || self.security.screen_locked() {
            return;
        }
        let Some(editor) = self.commands.triggers.editor.as_mut() else {
            return;
        };
        if editor.document.name.trim().is_empty() {
            self.commands.triggers.status = t!("trigger.nameRequired").into_owned();
            cx.notify();
            return;
        }
        editor.validate_draft();
        let mut document = editor.document.clone();
        if editor.validation_error.is_some()
            || document.set_trigger_document(editor.draft.clone()).is_err()
        {
            self.commands.triggers.status = t!("trigger.invalid").into_owned();
            cx.notify();
            return;
        }
        let expected = editor.expected.clone();
        let submitted = document.clone();
        self.commands.macros.busy = true;
        self.submit_store_request(
            0,
            store_mutation(StoreDomain::Commands, move |store| {
                store.upsert_terminal_macro(document, expected.as_ref())
            }),
            move |this, event, cx| {
                this.commands.macros.busy = false;
                match event.outcome {
                    Ok(catalog) => {
                        this.replace_terminal_macro_catalog(catalog);
                        if let Some(editor) = &mut this.commands.triggers.editor
                            && editor.document.id == submitted.id
                        {
                            editor.remember_saved(&submitted);
                        }
                        this.commands.triggers.status = t!("macro.saved").into_owned();
                        this.automation_save_completed(&submitted, cx);
                    }
                    Err(_) => {
                        this.commands.triggers.status = t!("macro.saveFailed").into_owned();
                        this.automation_save_failed();
                    }
                }
                cx.notify();
            },
            cx,
        );
    }

    pub(in crate::features) fn apply_trigger_input(
        &mut self,
        field: &str,
        text: String,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.commands.triggers.editor.as_mut() else {
            return;
        };
        self.commands.triggers.status.clear();
        match field {
            "name" => editor.document.name = text,
            "description" => editor.document.description = text,
            "pattern" => {
                editor.draft.pattern = text;
                editor.validate_draft();
            }
            "action.text" => {
                if let TriggerAction::SendText { text: value, .. } = &mut editor.draft.action {
                    *value = text;
                    editor.validate_draft();
                }
            }
            "cooldown" => {
                editor.cooldown_input = text;
                editor.validate_draft();
            }
            "connection_query" => {
                editor.connection_query = text;
            }
            _ => {}
        }
        cx.notify();
    }

    pub(in crate::features) fn apply_trigger_select(
        &mut self,
        field: &str,
        value: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.commands.triggers.editor.as_mut() else {
            return;
        };
        self.commands.triggers.status.clear();
        match field {
            "category" => {
                editor.document.category_id = (value != "uncategorized").then(|| value.to_owned());
            }
            "match_mode" => {
                editor.draft.match_mode = match value {
                    "regex" => TriggerMatchMode::Regex,
                    _ => TriggerMatchMode::Text,
                };
                editor.validate_draft();
            }
            "action_kind" => {
                let next = match value {
                    "send_key" => TriggerAction::SendKey {
                        key: TriggerKey::Space,
                    },
                    _ => TriggerAction::SendText {
                        text: String::new(),
                        append_enter: true,
                        interpret_escapes: false,
                    },
                };
                if std::mem::discriminant(&editor.draft.action) != std::mem::discriminant(&next) {
                    editor.draft.action = next;
                    editor.validate_draft();
                    self.forget_text_inputs("trigger.action.");
                    self.forget_send_command_selects("trigger.action.");
                }
            }
            "action.key" => {
                if let Some(key) = TriggerKey::from_id(value)
                    && let TriggerAction::SendKey { key: current } = &mut editor.draft.action
                {
                    *current = key;
                    editor.validate_draft();
                }
            }
            "scope" => {
                let next = match value {
                    "connections" => match &editor.draft.scope {
                        TriggerScope::Connections { connection_ids } => TriggerScope::Connections {
                            connection_ids: connection_ids.clone(),
                        },
                        TriggerScope::Global {} => TriggerScope::Connections {
                            connection_ids: Vec::new(),
                        },
                    },
                    "global" => TriggerScope::Global {},
                    _ => return,
                };
                editor.draft.scope = next;
                editor.validate_draft();
            }
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn set_trigger_bool_field(
        &mut self,
        field: &str,
        value: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.commands.triggers.editor.as_mut() else {
            return;
        };
        self.commands.triggers.status.clear();
        match field {
            "enabled" => editor.draft.enabled = value,
            "case_sensitive" => editor.draft.case_sensitive = value,
            "one_shot" => editor.draft.one_shot = value,
            "ignore_alternate_screen" => editor.draft.ignore_alternate_screen = value,
            "append_enter" => {
                if let TriggerAction::SendText { append_enter, .. } = &mut editor.draft.action {
                    *append_enter = value;
                }
            }
            "interpret_escapes" => {
                if let TriggerAction::SendText {
                    interpret_escapes, ..
                } = &mut editor.draft.action
                {
                    *interpret_escapes = value;
                }
            }
            _ => {}
        }
        editor.validate_draft();
        cx.notify();
    }

    pub(super) fn toggle_trigger_scope_connection(
        &mut self,
        connection_id: String,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.commands.triggers.editor.as_mut() else {
            return;
        };
        self.commands.triggers.status.clear();
        let TriggerScope::Connections { connection_ids } = &mut editor.draft.scope else {
            return;
        };
        if let Some(pos) = connection_ids.iter().position(|id| id == &connection_id) {
            connection_ids.remove(pos);
        } else {
            connection_ids.push(connection_id);
            connection_ids.sort_unstable();
        }
        editor.validate_draft();
        cx.notify();
    }

    pub(in crate::features) fn toggle_terminal_trigger_enabled(
        &mut self,
        document: TerminalMacro,
        cx: &mut Context<Self>,
    ) {
        if self.commands.macros.busy
            || self.security.screen_locked()
            || self.commands.triggers.toggle_blocked(&document)
        {
            return;
        }
        let Ok(mut trigger) = document.trigger_document() else {
            return;
        };
        if !trigger.enabled && trigger.validate().is_err() {
            self.commands.triggers.status = t!("trigger.invalid").into_owned();
            cx.notify();
            return;
        }
        self.commands.triggers.status.clear();
        trigger.enabled = !trigger.enabled;
        let expected = document.clone();
        let mut updated = document;
        if updated.set_trigger_document(trigger).is_err() {
            return;
        }
        let submitted = updated.clone();
        self.commands.macros.busy = true;
        self.submit_store_request(
            0,
            store_mutation(StoreDomain::Commands, move |store| {
                store.upsert_terminal_macro(updated, Some(&expected))
            }),
            move |this, event, cx| {
                this.commands.macros.busy = false;
                match event.outcome {
                    Ok(catalog) => {
                        this.replace_terminal_macro_catalog(catalog);
                        if let Some(editor) = &mut this.commands.triggers.editor
                            && editor.document.id == submitted.id
                        {
                            editor.remember_saved(&submitted);
                            editor.draft.enabled = editor.saved_draft.enabled;
                            editor.validate_draft();
                        }
                    }
                    Err(_) => {
                        this.commands.triggers.status = t!("macro.saveFailed").into_owned();
                    }
                }
                cx.notify();
            },
            cx,
        );
    }
}
