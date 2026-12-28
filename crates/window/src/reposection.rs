use crate::folds::Folds;
use crate::listrow::ListRow;
use crate::longlist::LongList;
use crate::repostool::{Group, GroupEditor, RepoNames, RepoRow, ReposAnswer, ReposState};
use crate::settingrow::SettingRow;
use crate::toolparts::{self, AddLine, Added};
use crate::tools::ToolAsk;
use eframe::egui::{
    self,
    text::{LayoutJob, TextFormat},
    IdSalt, RichText, Ui,
};
use prw_answers::repostool::ReposAct;
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::parts;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets;
use std::sync::Arc;

const ENVIRONMENTS_LABEL: &str =
    "Environments, one a line: name | GitOps repo | file | pattern with one capture for the deployed tag or commit";
const ENVIRONMENTS_HINT: &str = "dev | acme/deploys | shop/dev.yaml | tag: (\\S+)";
const ADD_REPO: &str = "+ add a repo";

pub struct ReposSection<'a> {
    pub state: &'a mut ReposState,
    pub folds: &'a mut Folds,
}

impl ReposSection<'_> {
    fn view(&self) -> Option<Arc<ReposAnswer>> {
        self.state.feed.answer.clone()
    }

    fn details_width(ui: &Ui) -> f32 {
        ui.painter()
            .layout_no_wrap(
                "Hide details".into(),
                theme::regular(theme::BODY),
                theme::tokens(ui.ctx()).text,
            )
            .size()
            .x
    }

    pub fn repos(&mut self, ui: &mut Ui, adding: &str, asks: &mut Vec<ToolAsk>) {
        let Some(view) = self.view() else {
            toolparts::unread(ui, self.state.feed.failed.as_deref());
            return;
        };
        if view.repos.is_empty() {
            toolparts::muted(ui, "No repos yet: add the first one below.");
            ui.add_space(theme::ROW_GAP);
            self.add(ui, adding, asks);
            return;
        }
        let t = theme::tokens(ui.ctx());
        let details_w = Self::details_width(ui);
        let head_w = ui
            .painter()
            .layout_no_wrap(
                "Auto review".into(),
                egui::TextStyle::Small.resolve(ui.style()),
                t.muted,
            )
            .size()
            .x;
        let box_w = ui.spacing().interact_size.y.max(ui.spacing().icon_width);
        let head_pad = (details_w + ui.spacing().item_spacing.x + theme::SECTION_GAP + box_w / 2.0
            - head_w / 2.0)
            .max(0.0);
        ui.horizontal(|ui| {
            toolparts::muted(ui, format!("{} watched", view.repos.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(head_pad);
                ui.label(RichText::new("Auto review").small().color(t.muted));
            });
        });
        let labels = self.state.labels(&view);
        LongList::new("repos", "Repos", "repo").show(
            ui,
            view.repos.len(),
            |at| IdSalt::new(&labels.repos[at].key),
            |ui, at| {
                ui.add_space(theme::ROW_GAP);
                self.repo(ui, &view, &view.repos[at], &labels.repos[at], asks);
            },
        );
        ui.add_space(theme::SECTION_BREAK);
        self.add(ui, adding, asks);
    }

    fn repo(
        &mut self,
        ui: &mut Ui,
        view: &ReposAnswer,
        repo: &RepoRow,
        names: &RepoNames,
        asks: &mut Vec<ToolAsk>,
    ) {
        let key = &names.key;
        let fold = Folds::repo(&repo.repo);
        let open = self.folds.open(&fold, false);
        ListRow::show(
            ui,
            |ui| {
                let words = if open { "Hide details" } else { "Details" };
                let details_w = Self::details_width(ui);
                ui.allocate_ui_with_layout(
                    egui::vec2(details_w, theme::ROW),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(details_w);
                        if widgets::link(ui, words, false).clicked() {
                            self.folds.keep(&fold, !open);
                        }
                    },
                );
                ui.add_space(theme::SECTION_GAP);
                let mut on = repo.on;
                let hover = if view.review_off {
                    "Auto review is off for all repos: turn it on in Settings › Reviews"
                } else {
                    ""
                };
                ui.add_enabled_ui(
                    !self.state.presses.is_flying(key) && !view.review_off,
                    |ui| {
                        let switch = controls::checkbox(ui, &mut on, "");
                        switch.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::accesskit::Role::CheckBox,
                                ui.is_enabled(),
                                on,
                                &names.switch,
                            )
                        });
                        let switch = if hover.is_empty() {
                            switch
                        } else {
                            widgets::disabled_tooltip(widgets::tooltip(switch, hover), hover)
                        };
                        if switch.changed() {
                            asks.push(ToolAsk::Repos {
                                key: key.clone(),
                                act: ReposAct::RepoSet {
                                    repo: repo.repo.clone(),
                                    key: "auto_review".into(),
                                    value: on.to_string(),
                                },
                            });
                        }
                    },
                );
            },
            |ui| {
                ui.horizontal(|ui| Self::repo_words(ui, repo));
            },
        );
        if open {
            self.details(ui, view, repo, key, asks);
            ui.add_space(theme::SECTION_GAP);
        }
        toolparts::said(
            ui,
            self.state
                .presses
                .said(key)
                .filter(|said| !said.ok || Self::has_note(&said.words)),
        );
    }

    fn has_note(words: &str) -> bool {
        let trimmed = words.trim();
        !trimmed.is_empty() && !trimmed.trim_end_matches('.').eq_ignore_ascii_case("saved")
    }

    fn owner_before_name(repo: &RepoRow) -> Option<&str> {
        let owner = repo.repo.strip_suffix(repo.name.as_str())?;
        owner.ends_with('/').then_some(owner)
    }

    fn repo_words(ui: &mut Ui, repo: &RepoRow) {
        let t = theme::tokens(ui.ctx());
        let (name_font, slug_font) = (theme::semibold(theme::BODY), theme::regular(theme::BODY));
        if let Some(owner) = Self::owner_before_name(repo) {
            let mut words = LayoutJob::default();
            words.append(owner, 0.0, TextFormat::simple(slug_font, t.muted));
            words.append(&repo.name, 0.0, TextFormat::simple(name_font, t.text));
            ui.add(egui::Label::new(words).truncate());
            return;
        }
        let room = (ui.available_width() - ui.spacing().item_spacing.x).max(0.0);
        let slug_width = parts::text_width(ui.ctx(), &repo.repo, slug_font.clone());
        let name_room = (room - slug_width).max(room / 2.0);
        ui.scope(|ui| {
            ui.set_max_width(name_room);
            let name = RichText::new(&repo.name).font(name_font).color(t.text);
            ui.add(egui::Label::new(name).truncate());
        });
        let slug = RichText::new(&repo.repo).font(slug_font).color(t.muted);
        ui.add(egui::Label::new(slug).truncate());
    }

    fn details(
        &mut self,
        ui: &mut Ui,
        view: &ReposAnswer,
        repo: &RepoRow,
        key: &str,
        asks: &mut Vec<ToolAsk>,
    ) {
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
                    let ask_key = key.to_string();
                    let ask_repo = repo.repo.clone();
                    if let Some(ask) = toolparts::typed(
                        ui,
                        &mut self.state.drafts,
                        &mut self.state.edits,
                        [&draft, saved, hint, &name],
                        theme::KIT_PREVIEW_MIN,
                        move |value| ToolAsk::Repos {
                            key: ask_key,
                            act: ReposAct::RepoSet {
                                repo: ask_repo,
                                key: field.into(),
                                value,
                            },
                        },
                    ) {
                        asks.push(ask);
                    }
                    ui.end_row();
                }
            });
        ui.add_space(theme::ROW_GAP);
        toolparts::muted(ui, ENVIRONMENTS_LABEL);
        let draft = format!("{key} environments");
        let name = format!("Environments of {}", repo.repo);
        let ask_key = key.to_string();
        let ask_repo = repo.repo.clone();
        if let Some(ask) = toolparts::typed_lines(
            ui,
            &mut self.state.drafts,
            &mut self.state.edits,
            [&draft, &repo.environments, ENVIRONMENTS_HINT, &name],
            move |value| ToolAsk::Repos {
                key: ask_key,
                act: ReposAct::RepoSet {
                    repo: ask_repo,
                    key: "environments".into(),
                    value,
                },
            },
        ) {
            asks.push(ask);
        }
        ui.add_space(theme::ROW_GAP);
        if self.state.stopping.as_deref() == Some(repo.repo.as_str()) {
            let question = format!("Stop watching {}? Its PRs leave PR Watch.", repo.repo);
            match toolparts::confirm(ui, &question, "Stop watching for good") {
                toolparts::Answer::Yes => asks.push(ToolAsk::Repos {
                    key: key.to_string(),
                    act: ReposAct::RepoStop {
                        repo: repo.repo.clone(),
                    },
                }),
                toolparts::Answer::No => self.state.stopping = None,
                toolparts::Answer::Waiting => {}
            }
        } else if widgets::stop_link(ui, &format!("Stop watching {}", repo.name)).clicked() {
            self.state.stopping = Some(repo.repo.clone());
        }
    }

    fn add(&mut self, ui: &mut Ui, adding: &str, asks: &mut Vec<ToolAsk>) {
        let line = AddLine {
            key: "add repo",
            hint: "owner/name",
            name: "Add a repo: owner/name",
            width: theme::KIT_FIELD_WIDTH,
        };
        match toolparts::add_line(ui, &mut self.state.drafts, &line) {
            Added::Open => asks.push(ToolAsk::OpenAddRepo),
            Added::Typed(repo) => asks.push(ToolAsk::AddRepo(repo)),
            Added::Nothing => {}
        }
        if !adding.is_empty() {
            ui.add_space(theme::ROW_GAP);
            toolparts::red(ui, adding);
        }
    }

    pub fn groups(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(view) = self.view() else {
            toolparts::unread(ui, self.state.feed.failed.as_deref());
            return;
        };
        let edited = self.state.group.now().and_then(|editor| {
            ListRow::edited(&editor.was, view.groups.iter().map(|g| g.name.as_str()))
        });
        for (at, group) in view.groups.iter().enumerate() {
            if at > 0 {
                ui.add_space(theme::SECTION_GAP);
            }
            if edited == Some(at) {
                self.editor(ui, &view, asks);
                continue;
            }
            self.group(ui, group);
            if self.state.dropping.as_deref() == Some(group.name.as_str()) {
                let question = "Remove this group? A rule that names it must go first.";
                match toolparts::confirm_remove(ui, question) {
                    toolparts::Answer::Yes => asks.push(ToolAsk::Repos {
                        key: format!("group {}", group.name),
                        act: ReposAct::GroupDrop {
                            name: group.name.clone(),
                        },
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
        if self.state.group.is_open() && edited.is_none() {
            if !view.groups.is_empty() {
                ui.add_space(theme::SECTION_GAP);
            }
            self.editor(ui, &view, asks);
        }
        if view.groups.is_empty() && !self.state.group.is_open() {
            toolparts::muted(ui, "No groups yet: + Add group makes the first one.");
        }
        ui.add_space(theme::ROW_GAP);
        if widgets::link(ui, "+ Add group", false).clicked() {
            self.state.open_group(GroupEditor::default());
        }
    }

    fn group(&mut self, ui: &mut Ui, group: &Group) {
        let asking = self.state.dropping.as_deref() == Some(group.name.as_str());
        ListRow::show(
            ui,
            |ui| {
                let links = ListRow::links(ui, ["Edit"], asking);
                if links.remove {
                    self.state.dropping = Some(group.name.clone());
                }
                let [edit] = links.own;
                if edit.clicked() {
                    self.state.open_group(GroupEditor {
                        was: group.name.clone(),
                        name: group.name.clone(),
                        logins: group.logins.clone(),
                        typing: String::new(),
                        repos: group.repos.clone(),
                        default: group.default,
                    });
                }
                if group.default {
                    parts::pill(ui, "Default", Tone::Muted, false);
                }
            },
            |ui| {
                SettingRow::name_label(ui, &group.name);
                toolparts::muted(ui, group.logins.join(", "));
                if !group.repos.is_empty() {
                    toolparts::muted(ui, format!("asked for {}", group.repos.join(", ")));
                }
            },
        );
    }

    fn editor_repos(ui: &mut Ui, view: &ReposAnswer, editor: &mut GroupEditor) {
        let mut gone = None;
        ui.horizontal_wrapped(|ui| {
            for (at, repo) in editor.repos.iter().enumerate() {
                ui.label(repo);
                let words = format!("Remove repo {repo}");
                if widgets::icon_button(ui, Icon::Cross, &words, false).clicked() {
                    gone = Some(at);
                }
            }
            let free: Vec<&str> = view
                .repos
                .iter()
                .map(|row| row.repo.as_str())
                .filter(|repo| !editor.repos.iter().any(|own| own == repo))
                .collect();
            if let Some(repo) = toolparts::pick(ui, "Add a repo to this group", ADD_REPO, &free) {
                editor.repos.push(repo);
            }
        });
        if let Some(at) = gone {
            editor.repos.remove(at);
        }
        controls::checkbox(ui, &mut editor.default, "Default group");
    }

    fn editor(&mut self, ui: &mut Ui, view: &ReposAnswer, asks: &mut Vec<ToolAsk>) {
        let Some(mut editor) = self.state.group.now().cloned() else {
            return;
        };
        let key = format!("group {}", editor.was);
        ui.horizontal_wrapped(|ui| {
            let res = ui.add(
                prw_ui::controls::field(&mut editor.name)
                    .hint_text("Group name")
                    .desired_width(theme::KIT_FIELD_WIDTH),
            );
            res.widget_info(|| {
                egui::WidgetInfo::labeled(egui::accesskit::Role::TextInput, true, "Group name")
            });
        });
        Self::editor_people(ui, &mut editor);
        Self::editor_repos(ui, view, &mut editor);
        let mut save = false;
        ui.horizontal_wrapped(|ui| {
            save = widgets::main_button(ui, "Save group").clicked();
            if widgets::link(ui, "Cancel", false).clicked() {
                self.state.group.close();
            }
        });
        if save {
            editor.take_typed();
            asks.push(ToolAsk::Repos {
                key: key.clone(),
                act: editor.act(),
            });
        }
        self.state.group.keep(editor);
        toolparts::said(ui, self.state.presses.said(&key).filter(|said| !said.ok));
        if let Some(wanted) = self.state.group.ask(ui) {
            self.state.open_group(wanted);
        }
    }

    fn editor_people(ui: &mut Ui, editor: &mut GroupEditor) {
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
            let res = ui.add(
                prw_ui::controls::field(&mut editor.typing)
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
                editor.take_typed();
                res.request_focus();
            }
        });
        if let Some(at) = gone {
            editor.logins.remove(at);
        }
    }
}
