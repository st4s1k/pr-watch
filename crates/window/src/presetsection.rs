use crate::listrow::ListRow;
use crate::repostool::{PresetEditor, PresetWanted, RefRow, ReposState};
use crate::settingrow::SettingRow;
use crate::toolparts::{self, AddLine, Added};
use crate::tools::ToolAsk;
use eframe::egui::{self, Align, Label, Layout, RichText, TextEdit, Ui, Vec2};
use prw_answers::repostool::ReposAct;
use prw_ui::icons::Icon;
use prw_ui::parts::text_width;
use prw_ui::theme;
use prw_ui::widgets;

const FIELDS: [(&str, &str, &str, &str); 6] = [
    (
        "title",
        "title",
        "Title",
        "What the chooser shows. No other preset may have it.",
    ),
    (
        "host",
        "host",
        "GitHub host",
        "Where its repos are. Empty: the host in Settings › Accounts.",
    ),
    (
        "jira_team",
        "jira_team",
        "Jira team",
        "The team's value in Jira's Team field. Optional.",
    ),
    (
        "hours_from",
        "hours",
        "Working hours from",
        "24 h, like 09:00. Applying turns your working hours on with these; empty: yours stay.",
    ),
    ("hours_to", "", "Working hours to", ""),
    (
        "check_interval",
        "check_interval",
        "Check PRs every (seconds)",
        "0 is manual, or at least 30. Empty: yours stays.",
    ),
];

pub struct PresetsSection<'a> {
    pub state: &'a mut ReposState,
}

impl PresetsSection<'_> {
    pub fn presets(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(view) = self.state.feed.answer.clone() else {
            toolparts::unread(ui, self.state.feed.failed.as_deref());
            return;
        };
        if let Some(why) = &view.presets.broken {
            toolparts::red(ui, why);
        }
        let items = &view.presets.items;
        let edited = self.state.preset.now().and_then(|editor| {
            ListRow::edited(&editor.was, items.iter().map(|item| item.title.as_str()))
        });
        for (at, item) in items.iter().enumerate() {
            if at > 0 {
                ui.add_space(theme::SECTION_GAP);
            }
            if edited == Some(at) {
                self.editor(ui, asks);
            } else {
                self.item(ui, &item.title, &item.facts, asks);
            }
        }
        if self.state.preset.is_open() && edited.is_none() {
            if !items.is_empty() {
                ui.add_space(theme::SECTION_GAP);
            }
            self.editor(ui, asks);
        }
        if items.is_empty() && !self.state.preset.is_open() {
            toolparts::muted(
                ui,
                "No team presets yet: + Add preset, below, makes the first one.",
            );
        }
        ui.add_space(theme::ROW_GAP);
        ui.horizontal_wrapped(|ui| {
            if widgets::link(ui, "+ Add preset", false).clicked() {
                self.open(asks, "blank", "");
            }
            if widgets::tooltip(
                widgets::link(ui, "+ Add from your config", false),
                "The repos you watch with their switches, your working hours, check interval and Jira team, as saved",
            )
            .clicked()
            {
                self.open(asks, "config", "");
            }
        });
        toolparts::said(ui, self.state.presses.said("preset use"));
        toolparts::said(
            ui,
            self.state
                .presses
                .said("preset delete")
                .filter(|said| !said.ok),
        );
    }

    fn open(&mut self, asks: &mut Vec<ToolAsk>, how: &str, title: &str) {
        let wanted = PresetWanted::Read {
            how: how.into(),
            title: title.into(),
        };
        self.open_wanted(asks, wanted);
    }

    fn open_wanted(&mut self, asks: &mut Vec<ToolAsk>, wanted: PresetWanted) {
        asks.extend(self.state.open_preset(wanted).map(|act| ToolAsk::Repos {
            key: "preset open".into(),
            act,
        }));
    }

    fn item(&mut self, ui: &mut Ui, title: &str, facts: &str, asks: &mut Vec<ToolAsk>) {
        let asking = self.state.deleting.as_deref() == Some(title);
        ListRow::show(
            ui,
            |ui| {
                let links = ListRow::links(ui, ["Use", "Edit", "Duplicate"], asking);
                if links.remove {
                    self.state.deleting = Some(title.to_string());
                }
                let [apply, edit, duplicate] = links.own;
                if duplicate.clicked() {
                    self.open(asks, "copy", title);
                }
                if edit.clicked() {
                    self.open(asks, "edit", title);
                }
                if widgets::tooltip(
                    apply,
                    &format!("Add the repos of {title} and set their switches"),
                )
                .clicked()
                {
                    asks.push(ToolAsk::Repos {
                        key: "preset use".into(),
                        act: ReposAct::PresetUse {
                            title: title.into(),
                        },
                    });
                }
            },
            |ui| {
                SettingRow::name_label(ui, title);
                toolparts::muted(ui, facts);
            },
        );
        if self.state.deleting.as_deref() == Some(title) {
            let question = format!("Remove {title}? This cannot be undone.");
            match toolparts::confirm_remove(ui, &question) {
                toolparts::Answer::Yes => asks.push(ToolAsk::Repos {
                    key: "preset delete".into(),
                    act: ReposAct::PresetDelete {
                        title: title.into(),
                    },
                }),
                toolparts::Answer::No => self.state.deleting = None,
                toolparts::Answer::Waiting => {}
            }
        }
    }

    fn editor(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(mut editor) = self.state.preset.now().cloned() else {
            return;
        };
        let errors = self.state.preset_errors.clone();
        ui.label(RichText::new(&editor.heading).font(theme::semibold(theme::BODY)));
        let label_width = FIELDS
            .iter()
            .map(|(_, _, label, _)| text_width(ui.ctx(), label, theme::regular(theme::BODY)))
            .fold(0.0, f32::max);
        for (field, error_key, label, help) in FIELDS {
            ui.add_space(theme::ROW_GAP);
            ui.horizontal(|ui| {
                let column = Vec2::new(label_width, theme::ICON_BUTTON.y);
                ui.allocate_ui_with_layout(column, Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(column.x);
                    toolparts::muted(ui, label);
                });
                let value = Self::field(&mut editor, field);
                let field_w = theme::KIT_PREVIEW_MIN.min(ui.available_width());
                let res = ui.add(prw_ui::controls::field(value).desired_width(field_w));
                res.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::accesskit::Role::TextInput, true, label)
                });
                if !help.is_empty() {
                    widgets::tooltip(res, help);
                }
            });
            if let Some(why) = errors.get(error_key).filter(|_| !error_key.is_empty()) {
                toolparts::red(ui, why);
            }
        }
        ui.add_space(theme::ROW_GAP);
        toolparts::muted(ui, "Repos");
        let repos_w = (theme::KIT_PREVIEW_MIN * 2.0).min(ui.available_width());
        let repos = ui.add(
            TextEdit::multiline(&mut editor.repos)
                .desired_rows(4)
                .desired_width(repos_w)
                .hint_text("acme/api | api | | off | why it is the team's"),
        );
        repos.widget_info(|| {
            egui::WidgetInfo::labeled(egui::accesskit::Role::MultilineTextInput, true, "Repos")
        });
        widgets::tooltip(
            repos,
            "One repo a line: owner/name | short name | host | off | why. The host empty is the preset's; off leaves automatic review off for it.",
        );
        for (key, why) in errors.iter().filter(|(key, _)| key.starts_with("repos")) {
            toolparts::red(ui, Self::repo_error(key, why));
        }
        let mut cancel = false;
        ui.add_space(theme::ROW_GAP);
        ui.horizontal(|ui| {
            if widgets::main_button(ui, "Save preset").clicked() {
                asks.push(ToolAsk::Repos {
                    key: "preset save".into(),
                    act: ReposAct::PresetSave {
                        editor: editor.clone(),
                    },
                });
            }
            cancel = widgets::link(ui, "Cancel", false).clicked();
        });
        toolparts::said(
            ui,
            self.state
                .presses
                .said("preset save")
                .filter(|said| !said.ok),
        );
        if cancel {
            self.state.preset.close();
        }
        self.state.preset.keep(editor);
        if let Some(wanted) = self.state.preset.ask(ui) {
            self.open_wanted(asks, wanted);
        }
    }

    fn repo_error(key: &str, why: &str) -> String {
        let at = key
            .strip_prefix("repos.")
            .and_then(|at| at.parse::<usize>().ok());
        match at {
            Some(at) => format!("Repo {}: {why}", at + 1),
            None => why.to_string(),
        }
    }

    fn field<'a>(editor: &'a mut PresetEditor, name: &str) -> &'a mut String {
        match name {
            "title" => &mut editor.title,
            "host" => &mut editor.host,
            "jira_team" => &mut editor.jira_team,
            "hours_from" => &mut editor.hours_from,
            "hours_to" => &mut editor.hours_to,
            _ => &mut editor.check_interval,
        }
    }

    pub fn refs(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(view) = self.state.feed.answer.clone() else {
            toolparts::unread(ui, self.state.feed.failed.as_deref());
            return;
        };
        for (at, row) in view.refs.rows.iter().enumerate() {
            if at > 0 {
                ui.scope(|ui| {
                    ui.set_max_width(Self::reference_width(ui));
                    ui.separator();
                });
            }
            Self::reference(ui, row, asks);
        }
        if view.refs.rows.is_empty() {
            toolparts::muted(
                ui,
                "No reference repos yet: add a repo, a folder or a Confluence page below.",
            );
        }
        ui.add_space(theme::SECTION_GAP);
        self.add_reference(ui, asks);
        if view.refs.rows.is_empty() {
            return;
        }
        ui.add_space(theme::ROW_GAP);
        let fetching = self.state.presses.is_flying("refs fetch");
        let words = if fetching { "Fetching…" } else { "Fetch now" };
        let fetch = ui
            .add_enabled_ui(!fetching, |ui| widgets::link(ui, words, false))
            .inner;
        if widgets::tooltip(
            fetch,
            "Fetch each repo and Confluence page now; nothing else changes",
        )
        .clicked()
        {
            asks.push(ToolAsk::Repos {
                key: "refs fetch".into(),
                act: ReposAct::RefsFetch,
            });
        }
        toolparts::said(ui, self.state.presses.said("refs fetch"));
    }

    fn reference_width(ui: &Ui) -> f32 {
        ui.available_width().min(theme::KIT_PREVIEW_MIN * 2.5)
    }

    fn reference(ui: &mut Ui, row: &RefRow, asks: &mut Vec<ToolAsk>) {
        let t = theme::tokens(ui.ctx());
        let size = Vec2::new(Self::reference_width(ui), theme::ICON_BUTTON.y);
        let ends = Layout::right_to_left(Align::Center);
        ui.allocate_ui_with_layout(size, ends, |ui| {
            let name = format!("Remove {}", row.name);
            if widgets::icon_button(ui, Icon::Cross, &name, false).clicked() {
                asks.push(ToolAsk::reference("refs.drop", &row.path));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let column = Vec2::new(theme::KIT_FIELD_WIDTH, theme::ICON_BUTTON.y);
                ui.allocate_ui_with_layout(column, Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(column.x);
                    let font = theme::semibold(theme::BODY);
                    let cut = text_width(ui.ctx(), &row.name, font.clone()) > ui.available_width();
                    let tip = if cut {
                        format!("{}\n{}", row.name, row.path)
                    } else {
                        row.path.clone()
                    };
                    let words = RichText::new(&row.name).font(font).color(t.text);
                    let label =
                        ui.add(Label::new(words).truncate().show_tooltip_when_elided(false));
                    widgets::tooltip(label, &tip);
                });
                let colour = if row.bad { t.red } else { t.muted };
                ui.add(Label::new(RichText::new(&row.line).color(colour)).wrap());
            });
        });
    }

    fn add_reference(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let line = AddLine {
            key: "refs",
            hint: "~/work/decisions or https://…",
            name: "Add a reference: folder or Confluence page",
            width: theme::KIT_PREVIEW_MIN,
        };
        match toolparts::add_line(ui, &mut self.state.drafts, &line) {
            Added::Open => asks.push(ToolAsk::OpenAddReference),
            Added::Typed(folder) => asks.push(ToolAsk::reference("refs.add", &folder)),
            Added::Nothing => {}
        }
        for key in ["refs", "refs drop"] {
            toolparts::said(ui, self.state.presses.said(key).filter(|said| !said.ok));
        }
    }
}
