use super::{Destination, Editor, Review};
use crate::features::{ZzClawTermApp, notes::NotesCatalogEvent};
use gpui::{AnyElement, Context, IntoElement, div, prelude::*};
use zzclawterm_core::{NoteSummary, ai::skills::Skill};
use zzclawterm_store::{StoreDomain, store_mutation};
use zzclawterm_ui::{
    ZzClawButton, ZzClawButtonVariant, ZzClawDropdownMenu, ZzClawMarkdown, ZzClawMenuItem,
    markdown::ZzClawMarkdownImagePolicy,
};
use rust_i18n::t;

fn review_text(doc: &Skill) -> String {
    format!("# {}\n\n{}\n\n{}", doc.title, doc.description, doc.body)
}

fn section(title: &str, body: &str) -> String {
    let date = zzclawterm_core::now_rfc3339();
    format!("## {} · {}\n\n{}", &date[..10], title.trim(), body.trim())
}

fn write_summary(
    store: &zzclawterm_store::ConnectionStore,
    target: Destination,
    title: String,
    body: String,
) -> Result<zzclawterm_core::NoteDocument, zzclawterm_store::StorageError> {
    match target {
        Destination::New(parent) => store.create_note(parent, Some(title), Some(body)),
        Destination::Append(selected) => {
            let Some(mut note) = store.get_note(&selected.id)? else {
                return Err(zzclawterm_store::StorageError::InvalidData(
                    "Missing note".into(),
                ));
            };
            if !note.markdown.is_empty() {
                note.markdown.push_str("\n\n");
            }
            note.markdown.push_str(&section(&title, &body));
            store
                .update_note(
                    &note.id,
                    note.title,
                    note.markdown,
                    selected.revision,
                    false,
                )
                .map(|result| result.note)
        }
    }
}

impl ZzClawTermApp {
    pub(super) fn select_skill_target(&mut self, name: Option<&str>, cx: &mut Context<Self>) {
        let old = name
            .and_then(|name| self.ai.skills.catalog.iter().find(|doc| doc.name == name))
            .cloned();
        if let Some(e) = self
            .ai
            .skills
            .dialog
            .as_mut()
            .and_then(|m| m.editing.as_mut())
        {
            if e.dirty {
                return;
            }
            e.note = None;
            e.before = old.clone();
            e.draft = old.unwrap_or_else(Skill::new);
            cx.notify();
        }
    }

    pub(super) fn select_note_target(&mut self, target: Destination, cx: &mut Context<Self>) {
        self.load_notes_if_needed(cx);
        if let Some(e) = self
            .ai
            .skills
            .dialog
            .as_mut()
            .and_then(|m| m.editing.as_mut())
        {
            e.note = Some(target);
            e.before = None;
            e.review = Review::Edit;
            cx.notify();
        }
    }

    pub(super) fn extraction_destination(&self, e: &Editor, cx: &mut Context<Self>) -> AnyElement {
        let mut choices = Vec::new();
        let label = if let Some(destination) = &e.note {
            choices.push(ZzClawMenuItem::action(t!("skills.root")).on_click(
                cx.listener(|app, _, _, cx| app.select_note_target(Destination::New(None), cx)),
            ));
            for folder in self.notes.folders() {
                let id = folder.id.clone();
                choices.push(
                    ZzClawMenuItem::action(format!(
                        "{} · {}",
                        t!("skills.createNote"),
                        self.note_folder_path(Some(&id))
                    ))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.select_note_target(Destination::New(Some(id.clone())), cx)
                    })),
                );
            }
            for note in self.notes.notes() {
                let doc = note.clone();
                let path = self.note_folder_path(note.parent_id.as_deref());
                choices.push(
                    ZzClawMenuItem::action(format!(
                        "{} · {path} / {}",
                        t!("skills.append"),
                        note.title
                    ))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.select_note_target(Destination::Append(doc.clone()), cx)
                    })),
                );
            }
            match destination {
                Destination::New(None) => t!("skills.root").to_string(),
                Destination::New(Some(id)) => format!(
                    "{} · {}",
                    t!("skills.createNote"),
                    self.note_folder_path(Some(id))
                ),
                Destination::Append(note) => format!(
                    "{} · {} / {}",
                    t!("skills.append"),
                    self.note_folder_path(note.parent_id.as_deref()),
                    note.title
                ),
            }
        } else {
            choices.push(
                ZzClawMenuItem::action(t!("skills.new"))
                    .on_click(cx.listener(|app, _, _, cx| app.select_skill_target(None, cx))),
            );
            for doc in &self.ai.skills.catalog {
                let name = doc.name.clone();
                choices.push(
                    ZzClawMenuItem::action(format!(
                        "{} · {} (/{name})",
                        t!("skills.update"),
                        doc.title
                    ))
                    .on_click(
                        cx.listener(move |app, _, _, cx| app.select_skill_target(Some(&name), cx)),
                    ),
                );
            }
            e.before
                .as_ref()
                .map(|doc| format!("{} · /{}", t!("skills.update"), doc.name))
                .unwrap_or_else(|| t!("skills.new").to_string())
        };
        ZzClawDropdownMenu::new("extraction-destination")
            .label(zzclawterm_core::truncate_preview(&label, 64))
            .select_trigger()
            .disabled(e.note.is_none() && e.dirty)
            .items(choices)
            .into_any_element()
    }

    pub(super) fn review_controls(&self, review: Review, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .gap_1()
            .children(
                [
                    (Review::Diff, "skills.diff"),
                    (Review::Edit, "common.edit"),
                    (Review::Preview, "skills.preview"),
                ]
                .map(|(mode, label)| {
                    ZzClawButton::new(label, t!(label))
                        .small()
                        .variant(if review == mode {
                            ZzClawButtonVariant::Primary
                        } else {
                            ZzClawButtonVariant::Secondary
                        })
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.show_skill_review(mode, cx);
                        }))
                }),
            )
            .into_any_element()
    }
    pub(super) fn show_skill_review(&mut self, mode: Review, cx: &mut Context<Self>) {
        let Some(e) = self
            .ai
            .skills
            .dialog
            .as_mut()
            .and_then(|m| m.editing.as_mut())
        else {
            return;
        };
        let Some(before) = e.before.as_ref() else {
            return;
        };
        e.review = mode;
        cx.notify();
        if mode != Review::Diff || e.diff.is_some() || e.diff_task.is_some() || before == &e.draft {
            return;
        }
        let old = review_text(before);
        let current = review_text(&e.draft);
        let job = cx
            .background_executor()
            .spawn(async move { zzclawterm_ai_gpui::knowledge::SkillDiff::between(&old, &current) });
        // Dropping the editor or changing its text cancels delivery of this plan.
        e.diff_task = Some(cx.spawn(async move |this, cx| {
            let diff = job.await;
            let _ = this.update(cx, |app, cx| {
                if let Some(e) = app
                    .ai
                    .skills
                    .dialog
                    .as_mut()
                    .and_then(|m| m.editing.as_mut())
                {
                    e.diff = Some(diff);
                    cx.notify();
                }
            });
        }));
    }

    pub(super) fn skill_review(&self, e: &Editor) -> AnyElement {
        if e.review == Review::Preview {
            return ZzClawMarkdown::new("skill-preview", review_text(&e.draft))
                .image_policy(ZzClawMarkdownImagePolicy::HttpsOnly)
                .into_any_element();
        }
        if e.before.as_ref() == Some(&e.draft) {
            return div().child(t!("skills.unchanged")).into_any_element();
        }
        match &e.diff {
            Some(diff) => diff.render(self.theme_palette()),
            None => div().child(t!("common.loading")).into_any_element(),
        }
    }

    pub(super) fn save_summary(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self
            .ai
            .skills
            .dialog
            .as_ref()
            .and_then(|m| m.editing.as_ref())
        else {
            return;
        };
        let Some(target) = editor.note.clone() else {
            return;
        };
        let title = editor.draft.title.trim().to_owned();
        let body = editor.draft.body.trim().to_owned();
        if title.is_empty() || body.is_empty() {
            self.skill_status("skills.noteFailed", cx);
            return;
        }
        if let Destination::Append(note) = &target
            && self.notes.blocks_ai_append(&note.id, cx)
        {
            self.skill_status("skills.noteConflict", cx);
            return;
        }
        let append = matches!(target, Destination::Append(_));
        let revision = self.ai.skills.revision;
        self.ai.skills.busy = true;
        let queued = self.submit_store_request(
            0,
            store_mutation(StoreDomain::Notes, move |store| {
                write_summary(store, target, title, body)
            }),
            move |app, event, cx| {
                app.ai.skills.busy = false;
                match event.outcome {
                    Ok(doc) => {
                        app.notes.upsert_note(NoteSummary::from(&doc));
                        cx.emit(NotesCatalogEvent::NoteUpserted {
                            id: doc.id.clone(),
                            revision: doc.revision,
                        });
                        if revision == app.ai.skills.revision
                            && let Some(m) = app.ai.skills.dialog.as_mut()
                        {
                            m.saved_note = Some(doc.id);
                            m.editing = None;
                            m.status = t!("skills.saved").to_string();
                            app.forget_text_inputs("skill.edit.");
                        }
                    }
                    Err(_) => {
                        app.refresh_notes(cx);
                        app.skill_status(
                            if append {
                                "skills.noteConflict"
                            } else {
                                "skills.noteFailed"
                            },
                            cx,
                        );
                    }
                }
                cx.notify();
            },
            cx,
        );
        if !queued {
            self.ai.skills.busy = false;
            self.skill_status("skills.noteFailed", cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{Destination, write_summary};
    use crate::test_support::TestConfigDir;
    use zzclawterm_core::NoteSummary;
    use zzclawterm_store::ConnectionStore;
    #[test]
    fn summary_appends_without_overwriting_newer_edits() {
        let dir = TestConfigDir::new("zzclawterm-summary");
        let store = ConnectionStore::open(dir.path()).unwrap();
        let doc = write_summary(
            &store,
            Destination::New(None),
            "Runbook".into(),
            "Original".into(),
        )
        .unwrap();
        let target = Destination::Append(NoteSummary::from(&doc));
        let appended = write_summary(
            &store,
            target.clone(),
            "Review".into(),
            "New section".into(),
        )
        .unwrap();
        assert_eq!(appended.id, doc.id);
        assert_eq!(appended.title, doc.title);
        assert!(appended.markdown.starts_with("Original\n\n## "));
        assert!(appended.markdown.ends_with("Review\n\nNew section"));
        assert!(write_summary(&store, target, "Other".into(), "Conflict".into()).is_err());
        assert_eq!(
            store.get_note(&doc.id).unwrap().unwrap().markdown,
            appended.markdown
        );
    }
}
