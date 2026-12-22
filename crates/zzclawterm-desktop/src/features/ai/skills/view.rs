use super::{Manager, Operation, Review};
use crate::features::{ZzClawTermApp, text_inputs::TextInputSetup};
use gpui::{AnyElement, Context, IntoElement, Window, div, prelude::*, px, rgb};
use rust_i18n::t;
use zzclawterm_core::ai::{AiAgentKind, AiMessageRole, skills::Skill};
use zzclawterm_ui::{ZzClawButton, ZzClawButtonVariant, ZzClawDialogWindowExt as _};

impl ZzClawTermApp {
    pub(in crate::features) fn open_skills(
        &mut self,
        answer: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_extraction(answer, false, window, cx);
    }
    pub(in crate::features::ai) fn open_extraction(
        &mut self,
        answer: Option<&str>,
        note: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_zzclaw_dialog(cx) {
            return;
        }
        self.ai.close_transient_menus();
        self.ai.skills.revision += 1;
        self.ai.skills.dialog = Some(Manager::default());
        if answer.is_some() && self.can_generate_skill() {
            self.prepare_skill(answer, cx);
            if note {
                self.select_note_target(super::Destination::New(None), cx);
            }
        }
        self.skill_job(Operation::Refresh, cx);
        let body = self.reactive_dialog_content(|app, _, cx| app.skills_body(cx), cx);
        let footer = self.reactive_dialog_content(|app, _, cx| app.skills_footer(cx), cx);
        let app = cx.entity();
        window.open_zzclaw_dialog(cx, move |dialog, _, _| {
            let app = app.clone();
            dialog
                .title(t!("skills.library"))
                .width(580.)
                .overlay_closable(false)
                .close_button(false)
                .on_ok(|_, _, _| false)
                .on_cancel(move |_, _, cx| app.update(cx, |app, cx| app.leave_skills(cx)))
                .content(body.clone())
                .footer(footer.clone())
        });
    }

    pub(super) fn can_generate_skill(&self) -> bool {
        self.ai.settings_enabled()
            && !self.ai.chat_or_agent_is_running()
            && !self.ai.history_is_pending()
            && self.ai.chat_agent_kind() == AiAgentKind::ZzClawTerm
            && self
                .ai
                .chat_messages()
                .iter()
                .any(|m| m.role == AiMessageRole::Assistant && !m.content.trim().is_empty())
    }

    fn leave_skills(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(m) = self.ai.skills.dialog.as_mut() else {
            return true;
        };
        if self.ai.skills.busy {
            return false;
        }
        if let Some(e) = m.editing.as_mut() {
            if e.dirty && !e.discard {
                e.discard = true;
                m.status = t!("skills.discard").to_string();
                cx.notify();
                return false;
            }
            self.ai.skills.revision += 1;
            m.generation = None;
            m.editing = None;
            m.status.clear();
            self.forget_text_inputs("skill.edit.");
            cx.notify();
            return false;
        }
        self.ai.skills.revision += 1;
        self.ai.skills.dialog = None;
        self.forget_text_inputs("skill.");
        true
    }

    fn skills_footer(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(m) = self.ai.skills.dialog.as_ref() else {
            return div().into_any_element();
        };
        let busy = self.ai.skills.busy;
        let editing = m.editing.is_some();
        let discard = m.editing.as_ref().is_some_and(|e| e.discard);
        let status = if busy {
            t!("common.loading").to_string()
        } else {
            m.status.clone()
        };
        let confirm = m
            .editing
            .as_ref()
            .is_some_and(|e| e.source.is_some() && e.before.is_some());
        let ready = m.editing.as_ref().is_none_or(|e| {
            e.before.as_ref() != Some(&e.draft)
                && (!confirm || (e.review == Review::Diff && e.diff.is_some()))
        });
        let controls =
            div()
                .flex()
                .gap_2()
                .justify_end()
                .child(
                    ZzClawButton::new(
                        "skill-leave",
                        t!(if discard {
                            "common.confirm"
                        } else if editing {
                            "common.cancel"
                        } else {
                            "common.close"
                        }),
                    )
                    .disabled(busy)
                    .on_click(cx.listener(|app, _, window, cx| {
                        if app.leave_skills(cx) {
                            window.close_zzclaw_dialog(cx);
                        }
                    })),
                )
                .when(discard, |row| {
                    row.child(ZzClawButton::new("skill-stay", t!("common.back")).on_click(
                        cx.listener(|app, _, _, cx| {
                            if let Some(m) = app.ai.skills.dialog.as_mut()
                                && let Some(e) = m.editing.as_mut()
                            {
                                e.discard = false;
                                m.status.clear();
                            }
                            cx.notify();
                        }),
                    ))
                })
                .when(
                    m.editing
                        .as_ref()
                        .is_some_and(|e| e.source.is_none() || e.dirty)
                        && !discard
                        && m.generation.is_none(),
                    |row| {
                        row.child(
                            ZzClawButton::new(
                                "skill-save",
                                t!(if confirm {
                                    "skills.confirmUpdate"
                                } else {
                                    "common.save"
                                }),
                            )
                            .variant(ZzClawButtonVariant::Primary)
                            .disabled(busy || !ready)
                            .on_click(cx.listener(|app, _, _, cx| {
                                if let Some(e) = app
                                    .ai
                                    .skills
                                    .dialog
                                    .as_ref()
                                    .and_then(|m| m.editing.as_ref())
                                {
                                    if e.note.is_some() {
                                        app.save_summary(cx);
                                        return;
                                    }
                                    if e.draft.document().is_none() {
                                        app.skill_status("skills.invalid", cx);
                                        return;
                                    }
                                    app.skill_job(
                                        Operation::Change(
                                            e.before.clone().map(Box::new),
                                            Some(Box::new(e.draft.clone())),
                                        ),
                                        cx,
                                    );
                                }
                            })),
                        )
                    },
                );
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .when(!status.is_empty(), |d| {
                d.child(div().text_sm().child(status))
            })
            .child(controls)
            .into_any_element()
    }

    fn skills_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(m) = &self.ai.skills.dialog else {
            return div().into_any_element();
        };
        if m.editing.is_some() {
            return self.skill_editor(cx);
        }
        let query = m.query.clone();
        let delete = m.delete.clone();
        let busy = self.ai.skills.busy;
        let palette = self.theme_palette();
        let can_use = self.native_skills_enabled() && !self.ai.chat_or_agent_is_running();
        let connection = self.skill_connection();
        let mut body = div()
            .flex()
            .flex_col()
            .w_full()
            .gap_2()
            .text_sm()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        ZzClawButton::new("skill-generate", t!("skills.fromChat"))
                            .small()
                            .variant(ZzClawButtonVariant::Primary)
                            .disabled(busy || !self.can_generate_skill())
                            .on_click(cx.listener(|app, _, _, cx| app.prepare_skill(None, cx))),
                    )
                    .child(
                        ZzClawButton::new("note-generate", t!("skills.summarize"))
                            .small()
                            .disabled(busy || !self.can_generate_skill())
                            .on_click(cx.listener(|app, _, _, cx| {
                                app.prepare_skill(None, cx);
                                app.select_note_target(super::Destination::New(None), cx);
                            })),
                    )
                    .child(
                        ZzClawButton::new("skill-new", t!("skills.new"))
                            .small()
                            .disabled(busy)
                            .on_click(cx.listener(|app, _, _, cx| {
                                app.edit_skill(Skill::new(), false, None, cx)
                            })),
                    )
                    .child(
                        ZzClawButton::new("skill-import", t!("skills.import"))
                            .small()
                            .disabled(busy)
                            .on_click(cx.listener(|app, _, _, cx| app.skill_file_picker(None, cx))),
                    )
                    .child(
                        ZzClawButton::new("skill-folder", t!("skills.folder"))
                            .small()
                            .disabled(busy)
                            .on_click(
                                cx.listener(|app, _, _, cx| cx.reveal_path(&app.skill_dir())),
                            ),
                    )
                    .child(
                        ZzClawButton::new("skill-refresh", t!("common.refresh"))
                            .small()
                            .disabled(busy)
                            .on_click(
                                cx.listener(|app, _, _, cx| app.skill_job(Operation::Refresh, cx)),
                            ),
                    ),
            )
            .child(div().w_full().h(px(32.)).child(self.search_input_box(
                "skill.search",
                &query,
                TextInputSetup::placeholder(t!("skills.search")),
                cx,
            )))
            .when(!self.native_skills_enabled(), |d| {
                d.child(
                    div()
                        .text_color(rgb(palette.text_muted))
                        .child(t!("skills.switch")),
                )
            });
        if let Some(id) = self
            .ai
            .skills
            .dialog
            .as_ref()
            .and_then(|m| m.saved_note.clone())
        {
            body = body.child(
                ZzClawButton::new("open-summary", t!("skills.openNote")).on_click(cx.listener(
                    move |app, _, window, cx| {
                        if app.leave_skills(cx) {
                            window.close_zzclaw_dialog(cx);
                            app.open_note_editor(id.clone(), cx);
                        }
                    },
                )),
            );
        }
        let mut count = 0;
        for doc in self
            .ai
            .skills
            .catalog
            .iter()
            .filter(|doc| doc.matches(&query))
        {
            count += 1;
            let name = doc.name.clone();
            let edit = doc.clone();
            let export = doc.clone();
            let toggle = doc.clone();
            let remove = doc.clone();
            let confirm = delete.as_ref() == Some(&doc.name);
            let scope = if doc.connection.is_none() {
                t!("skills.global")
            } else {
                t!("skills.connection")
            };
            body = body.child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .border_1()
                    .border_color(rgb(palette.border))
                    .rounded_md()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().truncate().child(doc.title.clone()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(palette.text_muted))
                                    .child(scope),
                            )
                            .child(
                                ZzClawButton::new(format!("use-{name}"), format!("/{name}"))
                                    .small()
                                    .disabled(
                                        busy || !can_use || !doc.available(connection.as_deref()),
                                    )
                                    .on_click(cx.listener(move |app, _, window, cx| {
                                        let draft = app.ai.chat_prompt_draft().to_string();
                                        if !app.leave_skills(cx) {
                                            return;
                                        }
                                        window.close_zzclaw_dialog(cx);
                                        let args =
                                            match zzclawterm_core::ai::skills::invocation(&draft) {
                                                Some(old)
                                                    if app
                                                        .ai
                                                        .skills
                                                        .catalog
                                                        .iter()
                                                        .any(|doc| doc.name == old) =>
                                                {
                                                    draft.trim_start()[old.len() + 1..].trim_start()
                                                }
                                                _ => &draft,
                                            };
                                        app.set_ai_prompt_draft(format!("/{name} {args}"), cx);
                                        app.focus_text_input_if_present(
                                            "ai.chat.prompt",
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .text_color(rgb(palette.text_muted))
                            .child(zzclawterm_core::truncate_preview(&doc.description, 160)),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .flex_wrap()
                            .child(
                                ZzClawButton::new(format!("edit-{}", doc.name), t!("common.edit"))
                                    .small()
                                    .disabled(busy)
                                    .on_click(cx.listener(move |app, _, _, cx| {
                                        app.edit_skill(edit.clone(), true, None, cx)
                                    })),
                            )
                            .child(
                                ZzClawButton::new(
                                    format!("enable-{}", doc.name),
                                    t!(if doc.enabled {
                                        "skills.disable"
                                    } else {
                                        "skills.enable"
                                    }),
                                )
                                .small()
                                .disabled(busy)
                                .on_click(cx.listener(
                                    move |app, _, _, cx| {
                                        let mut next = toggle.clone();
                                        next.enabled = !next.enabled;
                                        app.skill_job(
                                            Operation::Change(
                                                Some(Box::new(toggle.clone())),
                                                Some(Box::new(next)),
                                            ),
                                            cx,
                                        );
                                    },
                                )),
                            )
                            .child(
                                ZzClawButton::new(
                                    format!("export-{}", doc.name),
                                    t!("skills.export"),
                                )
                                .small()
                                .disabled(busy)
                                .on_click(cx.listener(
                                    move |app, _, _, cx| {
                                        app.skill_file_picker(Some(export.clone()), cx)
                                    },
                                )),
                            )
                            .child(
                                ZzClawButton::new(
                                    format!("delete-{}", doc.name),
                                    t!(if confirm {
                                        "skills.confirmDelete"
                                    } else {
                                        "common.delete"
                                    }),
                                )
                                .small()
                                .disabled(busy)
                                .variant(if confirm {
                                    ZzClawButtonVariant::Danger
                                } else {
                                    ZzClawButtonVariant::Ghost
                                })
                                .on_click(cx.listener(
                                    move |app, _, _, cx| {
                                        if confirm {
                                            app.skill_job(
                                                Operation::Change(
                                                    Some(Box::new(remove.clone())),
                                                    None,
                                                ),
                                                cx,
                                            );
                                        } else if let Some(m) = &mut app.ai.skills.dialog {
                                            m.delete = Some(remove.name.clone());
                                            cx.notify();
                                        }
                                    },
                                )),
                            )
                            .when(confirm, |row| {
                                row.child(
                                    ZzClawButton::new("skill-undo-delete", t!("common.cancel"))
                                        .small()
                                        .on_click(cx.listener(|app, _, _, cx| {
                                            if let Some(m) = &mut app.ai.skills.dialog {
                                                m.delete = None;
                                                cx.notify();
                                            }
                                        })),
                                )
                            }),
                    ),
            );
        }
        body.when(count == 0 && !busy, |d| d.child(t!("skills.empty")))
            .into_any_element()
    }

    fn skill_editor(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(m) = self.ai.skills.dialog.as_ref() else {
            return div().into_any_element();
        };
        let Some(e) = m.editing.as_ref() else {
            return div().into_any_element();
        };
        let mut body = div().flex().w_full().flex_col().gap_2().text_sm();
        if m.generation.is_some() || self.ai.skills.busy {
            return body.child(t!("common.loading")).into_any_element();
        }
        if let Some(source) = &e.source {
            let whole = source.whole;
            let regenerate = e.dirty;
            body = body.child(self.extraction_destination(e, cx));
            if e.before.is_some() {
                body = body.child(t!("skills.shareOld"));
            }
            body = body.child(t!("skills.disclosure")).child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children([true, false].map(|all| {
                        ZzClawButton::new(
                            format!("skill-whole-{all}"),
                            t!(if all { "skills.whole" } else { "skills.turn" }),
                        )
                        .small()
                        .variant(if all == whole {
                            ZzClawButtonVariant::Primary
                        } else {
                            ZzClawButtonVariant::Secondary
                        })
                        .on_click(cx.listener(move |app, _, _, cx| {
                            if let Some(s) = app
                                .ai
                                .skills
                                .dialog
                                .as_mut()
                                .and_then(|m| m.editing.as_mut())
                                .and_then(|e| e.source.as_mut())
                            {
                                s.whole = all;
                            }
                            cx.notify();
                        }))
                    }))
                    .child(
                        ZzClawButton::new(
                            "skill-extract",
                            t!(if regenerate {
                                "skills.regenerate"
                            } else if e.note.is_some() {
                                "skills.generateNote"
                            } else if e.before.is_some() {
                                "skills.generateUpdate"
                            } else {
                                "skills.generate"
                            }),
                        )
                        .small()
                        .on_click(cx.listener(|app, _, _, cx| app.generate_skill(cx))),
                    ),
            );
            if !regenerate {
                return body.into_any_element();
            }
        }
        let note = e.note.is_some();
        let updating = e.source.is_some() && e.before.is_some();
        if updating {
            body = body.child(self.review_controls(e.review, cx));
            if e.review != Review::Edit {
                return body.child(self.skill_review(e)).into_any_element();
            }
        }
        let current = self.skill_connection();
        let doc = e.draft.clone();
        let existing = e.before.is_some();
        let scoped = doc.connection.is_some();
        for (field, key, value) in [
            ("title", "skills.title", doc.title),
            ("name", "skills.name", doc.name),
            ("description", "skills.description", doc.description),
            ("body", "Markdown", doc.body),
        ] {
            if note && matches!(field, "name" | "description") {
                continue;
            }
            let label = if key == "Markdown" {
                "Markdown".into()
            } else {
                t!(key).to_string()
            };
            body = body.child(label);
            if field == "name" && existing {
                body = body.child(format!("/{value}"));
                continue;
            }
            let multi = field == "body";
            let setup = if multi {
                TextInputSetup::multi_line("")
            } else {
                TextInputSetup::placeholder("")
            };
            let height = px(if multi { 188. } else { 32. });
            body = body.child(
                div().w_full().h(height).flex_none().child(
                    self.text_input_box(format!("skill.edit.{field}"), &value, setup, cx)
                        .height(height),
                ),
            );
        }
        if note || updating {
            return body.into_any_element();
        }
        body.child(div().flex().gap_2().children([false, true].map(|local| {
            let id = current.clone();
            ZzClawButton::new(
                format!("skill-scope-{local}"),
                t!(if local {
                    "skills.connection"
                } else {
                    "skills.global"
                }),
            )
            .small()
            .variant(if scoped == local {
                ZzClawButtonVariant::Primary
            } else {
                ZzClawButtonVariant::Secondary
            })
            .disabled(local && id.is_none())
            .on_click(cx.listener(move |app, _, _, cx| {
                if let Some(e) = app
                    .ai
                    .skills
                    .dialog
                    .as_mut()
                    .and_then(|m| m.editing.as_mut())
                {
                    e.draft.connection = if local { id.clone() } else { None };
                    e.dirty = true;
                    cx.notify();
                }
            }))
        })))
        .into_any_element()
    }
}
