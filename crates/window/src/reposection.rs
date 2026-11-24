// Settings › Repos & rules, drawn (the repos and the groups): each repo with its Auto review switch and, under Details, its short
// name, host, local folder and Auto-rebase check and Stop watching, which asks first; Add repo and a typed owner/name; each
// group with its logins, an editor to rename it and add or remove logins, and Add group. A change is a press asked of `prw`
// and kept at once; a refusal says its rule under the row.
use crate::folds::Folds;
use crate::repostool::{GroupEditor, ReposAnswer, ReposState};
use crate::toolparts;
use crate::tools::ToolAsk;
use eframe::egui::{self, RichText, Ui};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets;
use serde_json::json;
use std::sync::Arc;

/// The repos and the groups over their state.
pub struct ReposSection<'a> {
    pub state: &'a mut ReposState,
    pub folds: &'a mut Folds,
}

impl ReposSection<'_> {
    fn view(&self) -> Option<Arc<ReposAnswer>> {
        self.state.feed.answer.clone()
    }

    /// While the section is not in: why the read failed, or that it reads.
    pub fn unread(&self, ui: &mut Ui) {
        match &self.state.feed.failed {
            Some(why) => toolparts::red(ui, why),
            None => toolparts::muted(ui, "Reading…"),
        }
    }

    /// The watched repos, how many, and a way to add one.
    pub fn repos(&mut self, ui: &mut Ui, adding: &str, asks: &mut Vec<ToolAsk>) {
        let Some(view) = self.view() else {
            self.unread(ui);
            return;
        };
        toolparts::muted(ui, &format!("{} watched", view.repos.len()));
        for repo in &view.repos {
            ui.add_space(theme::ROW_GAP);
            self.repo(ui, &view, repo, asks);
        }
        ui.add_space(theme::KIT_SECTION_GAP);
        self.add(ui, adding, asks);
    }

    fn repo(
        &mut self,
        ui: &mut Ui,
        view: &ReposAnswer,
        repo: &crate::repostool::RepoRow,
        asks: &mut Vec<ToolAsk>,
    ) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let key = format!("repo {}", repo.repo);
        let fold = format!("repo details {}", repo.repo);
        let open = self.folds.open(&fold, false);
        ui.horizontal_wrapped(|ui| {
            let mut on = repo.on;
            let name = format!("Auto review {}", repo.repo);
            let hover = if view.review_off {
                "Automatic review is off for all repos: turn it on in Settings › Automation"
            } else {
                ""
            };
            ui.add_enabled_ui(!self.state.presses.is_flying(&key), |ui| {
                let switch = widgets::switch(ui, &mut on, &name);
                let switch = if hover.is_empty() { switch } else { switch.on_hover_text(hover) };
                if switch.changed() {
                    asks.push(ToolAsk::Repos {
                        key: key.clone(),
                        body: json!({"do": "repo.set", "repo": repo.repo, "key": "auto_review", "value": on.to_string()}),
                    });
                }
            });
            let dim = if view.review_off { t.dim } else { t.text };
            ui.label(RichText::new("Auto review").color(dim));
            ui.label(RichText::new(&repo.name).font(theme::semibold(theme::BODY)).color(t.text));
            ui.label(RichText::new(&repo.repo).color(t.muted));
            let words = if open { "Hide details" } else { "Details" };
            if widgets::link(ui, words, false).clicked() {
                self.folds.keep(&fold, !open);
            }
        });
        if open {
            self.details(ui, view, repo, asks);
        }
        toolparts::said(ui, self.state.presses.said(&key).filter(|said| !said.ok));
    }

    /// A repo's details: four texts kept when you leave them, and Stop watching.
    fn details(
        &mut self,
        ui: &mut Ui,
        view: &ReposAnswer,
        repo: &crate::repostool::RepoRow,
        asks: &mut Vec<ToolAsk>,
    ) {
        let key = format!("repo {}", repo.repo);
        let host_hint = format!("{} (your default)", view.host);
        let fields: [(&str, &str, &str, &str); 4] = [
            ("name", "Short name", &repo.name, ""),
            ("host", "Host", &repo.host, host_hint.as_str()),
            (
                "folder",
                "Local folder",
                &repo.folder,
                "empty: a copy PR Watch keeps",
            ),
            (
                "rebase_check",
                "Auto-rebase check",
                &repo.rebase_check,
                "none, e.g. make test",
            ),
        ];
        egui::Grid::new(("repo details", &repo.repo))
            .num_columns(2)
            .show(ui, |ui| {
                for (field, label, saved, hint) in fields {
                    toolparts::muted(ui, label);
                    let draft = format!("{key} {field}");
                    let name = format!("{label} of {}", repo.repo);
                    if let Some(value) = toolparts::typed(
                        ui,
                        &mut self.state.drafts,
                        &draft,
                        saved,
                        hint,
                        &name,
                        theme::KIT_PREVIEW_MIN,
                    ) {
                        asks.push(ToolAsk::Repos {
                            key: key.clone(),
                            body: json!({"do": "repo.set", "repo": repo.repo, "key": field, "value": value}),
                        });
                    }
                    ui.end_row();
                }
            });
        ui.add_space(theme::ROW_GAP);
        if self.state.stopping.as_deref() == Some(repo.repo.as_str()) {
            let question = format!("Stop watching {}? Its PRs leave PR Watch.", repo.repo);
            match toolparts::confirm(ui, &question, "Stop watching for good") {
                toolparts::Answer::Yes => asks.push(ToolAsk::Repos {
                    key: key.clone(),
                    body: json!({"do": "repo.stop", "repo": repo.repo}),
                }),
                toolparts::Answer::No => self.state.stopping = None,
                toolparts::Answer::Waiting => {}
            }
        } else if widgets::stop_link(ui, &format!("Stop watching {}", repo.name)).clicked() {
            self.state.stopping = Some(repo.repo.clone());
        }
    }

    /// Add repo: the dialog that lists your repos, and a typed owner/name with Add.
    fn add(&mut self, ui: &mut Ui, adding: &str, asks: &mut Vec<ToolAsk>) {
        let mut typed = self
            .state
            .drafts
            .get("add repo")
            .cloned()
            .unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            if ui.button("Add repo…").clicked() {
                asks.push(ToolAsk::OpenAddRepo);
            }
            let res = ui.add(
                egui::TextEdit::singleline(&mut typed)
                    .hint_text("owner/name")
                    .desired_width(theme::KIT_FIELD_WIDTH),
            );
            res.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::accesskit::Role::TextInput,
                    true,
                    "Add a repo: owner/name",
                )
            });
            let enter = res.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let go = widgets::link(ui, "Add", false).clicked() || enter;
            if go && !typed.trim().is_empty() {
                asks.push(ToolAsk::AddRepo(typed.trim().to_string()));
            }
        });
        if typed.is_empty() {
            self.state.drafts.remove("add repo");
        } else {
            self.state.drafts.insert("add repo".into(), typed);
        }
        if !adding.is_empty() {
            ui.add_space(theme::ROW_GAP);
            toolparts::red(ui, adding);
        }
    }

    /// Groups: each with its logins, Edit and Remove; the editor in the row's place; Add group.
    pub fn groups(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(view) = self.view() else {
            self.unread(ui);
            return;
        };
        let t = theme::tokens(ui.ctx());
        for group in &view.groups {
            let editing = self
                .state
                .group
                .as_ref()
                .is_some_and(|g| g.was == group.name);
            if editing {
                self.editor(ui, asks);
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(&group.name)
                        .font(theme::semibold(theme::BODY))
                        .color(t.text),
                );
                toolparts::muted(ui, &group.logins.join(", "));
                if widgets::link(ui, "Edit", false).clicked() {
                    self.state.group = Some(GroupEditor {
                        was: group.name.clone(),
                        name: group.name.clone(),
                        logins: group.logins.clone(),
                        typing: String::new(),
                    });
                }
                if self.state.dropping.as_deref() != Some(group.name.as_str())
                    && widgets::stop_link(ui, "Remove").clicked()
                {
                    self.state.dropping = Some(group.name.clone());
                }
            });
            if self.state.dropping.as_deref() == Some(group.name.as_str()) {
                let question = "Remove this group? A rule that names it must go first.";
                match toolparts::confirm(ui, question, "Remove for good") {
                    toolparts::Answer::Yes => asks.push(ToolAsk::Repos {
                        key: format!("group {}", group.name),
                        body: json!({"do": "group.drop", "name": group.name}),
                    }),
                    toolparts::Answer::No => self.state.dropping = None,
                    toolparts::Answer::Waiting => {}
                }
            }
            toolparts::said(
                ui,
                self.state
                    .presses
                    .said(&format!("group {}", group.name))
                    .filter(|s| !s.ok),
            );
        }
        if self.state.group.as_ref().is_some_and(|g| g.was.is_empty()) {
            self.editor(ui, asks);
        }
        if view.groups.is_empty() && self.state.group.is_none() {
            toolparts::muted(ui, "No groups yet.");
        }
        ui.add_space(theme::ROW_GAP);
        if ui.button("+ Add group").clicked() {
            self.state.group = Some(GroupEditor::default());
        }
    }

    /// The group's editor: its name, its logins each with a way to remove it, a login to add, Save and Cancel.
    fn editor(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(mut editor) = self.state.group.clone() else {
            return;
        };
        let key = format!("group {}", editor.was);
        ui.horizontal_wrapped(|ui| {
            let res = ui.add(
                egui::TextEdit::singleline(&mut editor.name)
                    .hint_text("Group name")
                    .desired_width(theme::KIT_FIELD_WIDTH),
            );
            res.widget_info(|| {
                egui::WidgetInfo::labeled(egui::accesskit::Role::TextInput, true, "Group name")
            });
        });
        let mut gone = None;
        ui.horizontal_wrapped(|ui| {
            for (at, login) in editor.logins.iter().enumerate() {
                ui.label(login);
                if widgets::icon_button(ui, Icon::Cross, &format!("Remove {login}"), false)
                    .clicked()
                {
                    gone = Some(at);
                }
            }
        });
        if let Some(at) = gone {
            editor.logins.remove(at);
        }
        let mut save = false;
        ui.horizontal_wrapped(|ui| {
            let res = ui.add(
                egui::TextEdit::singleline(&mut editor.typing)
                    .hint_text("+ add a GitHub login")
                    .desired_width(theme::KIT_FIELD_WIDTH),
            );
            res.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::accesskit::Role::TextInput,
                    true,
                    "Add a GitHub login to this group",
                )
            });
            if res.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let login = editor.typing.trim().trim_start_matches('@').to_string();
                if !login.is_empty() && !editor.logins.contains(&login) {
                    editor.logins.push(login);
                }
                editor.typing.clear();
                res.request_focus();
            }
            save = widgets::main_button(ui, "Save group").clicked();
            if widgets::link(ui, "Cancel", false).clicked() {
                self.state.group = None;
            }
        });
        if save {
            let login = editor.typing.trim().trim_start_matches('@').to_string();
            if !login.is_empty() && !editor.logins.contains(&login) {
                editor.logins.push(login);
            }
            editor.typing.clear();
            asks.push(ToolAsk::Repos {
                key: key.clone(),
                body: editor.press(),
            });
        }
        if self.state.group.is_some() {
            self.state.group = Some(editor);
        }
        toolparts::said(ui, self.state.presses.said(&key).filter(|said| !said.ok));
    }
}
