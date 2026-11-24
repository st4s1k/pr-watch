// Settings › Repos & rules, drawn (team presets and the reference repos). Team presets: New preset, New from your config, and
// each of yours with its facts and Use, Edit, Duplicate and Delete (which asks first); an editor with the preset's fields, each
// refused field saying its rule. Use adds the preset's repos and sets their switches at once, and Undo last save puts it back.
// Reference repos: the folders, one a line, kept when you leave them, each with when it was fetched and what it reads, and Fetch
// now. A press is asked of `prw`, which keeps it and says what it did.
use crate::repostool::{PresetEditor, ReposState};
use crate::toolparts;
use crate::tools::ToolAsk;
use eframe::egui::{self, RichText, TextEdit, Ui};
use prw_ui::theme;
use prw_ui::widgets;
use serde_json::json;

/// What an editor field holds and how it is named: (field of the editor, the key `prw` names its error by, label, help).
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
        "Where its repos are. Empty: the host in Settings › GitHub.",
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

/// The presets and the reference repos over their state.
pub struct PresetsSection<'a> {
    pub state: &'a mut ReposState,
}

impl PresetsSection<'_> {
    fn unread(&self, ui: &mut Ui) {
        match &self.state.feed.failed {
            Some(why) => toolparts::red(ui, why),
            None => toolparts::muted(ui, "Reading…"),
        }
    }

    /// Team presets.
    pub fn presets(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(view) = self.state.feed.answer.clone() else {
            self.unread(ui);
            return;
        };
        if let Some(why) = &view.presets.broken {
            toolparts::red(ui, why);
        }
        if self.state.preset.is_some() {
            self.editor(ui, asks);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("New preset").clicked() {
                Self::open(asks, "blank", "");
            }
            if ui
                .button("New from your config")
                .on_hover_text("The repos you watch with their switches, your working hours, check interval and Jira team, as saved")
                .clicked()
            {
                Self::open(asks, "config", "");
            }
        });
        for item in &view.presets.items {
            ui.add_space(theme::ROW_GAP);
            self.item(ui, &item.title, &item.facts, asks);
        }
        if view.presets.items.is_empty() {
            ui.add_space(theme::ROW_GAP);
            toolparts::muted(ui, "No team presets here.");
        }
        toolparts::said(ui, self.state.presses.said("preset use"));
        toolparts::said(
            ui,
            self.state
                .presses
                .said("preset delete")
                .filter(|said| !said.ok),
        );
    }

    fn open(asks: &mut Vec<ToolAsk>, how: &str, title: &str) {
        asks.push(ToolAsk::Repos {
            key: "preset open".into(),
            body: json!({"do": "preset.open", "how": how, "title": title}),
        });
    }

    fn item(&mut self, ui: &mut Ui, title: &str, facts: &str, asks: &mut Vec<ToolAsk>) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(title)
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            toolparts::muted(ui, facts);
        });
        ui.horizontal_wrapped(|ui| {
            if widgets::link(ui, "Use", false)
                .on_hover_text(format!("Add the repos of {title} and set their switches"))
                .clicked()
            {
                asks.push(ToolAsk::Repos {
                    key: "preset use".into(),
                    body: json!({"do": "preset.use", "title": title}),
                });
            }
            if widgets::link(ui, "Edit", false).clicked() {
                Self::open(asks, "edit", title);
            }
            if widgets::link(ui, "Duplicate", false).clicked() {
                Self::open(asks, "copy", title);
            }
            if self.state.deleting.as_deref() != Some(title)
                && widgets::stop_link(ui, "Delete").clicked()
            {
                self.state.deleting = Some(title.to_string());
            }
        });
        if self.state.deleting.as_deref() == Some(title) {
            let question =
                format!("Delete {title}? Your preset is removed. This cannot be undone.");
            match toolparts::confirm(ui, &question, "Delete for good") {
                toolparts::Answer::Yes => asks.push(ToolAsk::Repos {
                    key: "preset delete".into(),
                    body: json!({"do": "preset.delete", "title": title}),
                }),
                toolparts::Answer::No => self.state.deleting = None,
                toolparts::Answer::Waiting => {}
            }
        }
    }

    /// The editor: its fields in a grid, the repos one a line, Save and Cancel.
    fn editor(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(mut editor) = self.state.preset.clone() else {
            return;
        };
        let errors = self.state.preset_errors.clone();
        ui.label(RichText::new(&editor.heading).font(theme::semibold(theme::BODY)));
        for (field, error_key, label, help) in FIELDS {
            ui.add_space(theme::ROW_GAP);
            ui.horizontal_wrapped(|ui| {
                toolparts::muted(ui, label);
                let value = Self::field(&mut editor, field);
                let res = ui.add(TextEdit::singleline(value).desired_width(theme::KIT_PREVIEW_MIN));
                res.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::accesskit::Role::TextInput, true, label)
                });
                if !help.is_empty() {
                    res.on_hover_text(help);
                }
            });
            if let Some(why) = errors.get(error_key).filter(|_| !error_key.is_empty()) {
                toolparts::red(ui, why);
            }
        }
        ui.add_space(theme::ROW_GAP);
        toolparts::muted(ui, "Repos");
        let repos = ui.add(
            TextEdit::multiline(&mut editor.repos)
                .desired_rows(4)
                .desired_width(theme::KIT_PREVIEW_MIN * 2.0)
                .hint_text("acme/api | api | | off | why it is the team's"),
        );
        repos.widget_info(|| {
            egui::WidgetInfo::labeled(egui::accesskit::Role::MultilineTextInput, true, "Repos")
        });
        repos.on_hover_text("One repo a line: owner/name | short name | host | off | why. The host empty is the preset's; off leaves automatic review off for it.");
        for (key, why) in errors.iter().filter(|(key, _)| key.starts_with("repos")) {
            toolparts::red(ui, &format!("{key}: {why}"));
        }
        let mut cancel = false;
        ui.add_space(theme::ROW_GAP);
        ui.horizontal(|ui| {
            if widgets::main_button(ui, "Save preset").clicked() {
                asks.push(ToolAsk::Repos {
                    key: "preset save".into(),
                    body: json!({"do": "preset.save", "editor": editor}),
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
        ui.add_space(theme::SECTION_GAP);
        if cancel {
            self.state.preset = None;
            self.state.preset_errors.clear();
        } else {
            self.state.preset = Some(editor);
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

    /// Reference repos: the folders as typed, one a line, kept when you leave the box.
    pub fn folders(&mut self, ui: &mut Ui, saved: &str, asks: &mut Vec<ToolAsk>) {
        let mut text = self
            .state
            .drafts
            .get("refs")
            .cloned()
            .unwrap_or_else(|| saved.to_string());
        let res = ui.add(
            TextEdit::multiline(&mut text)
                .desired_rows(3)
                .desired_width(theme::KIT_PREVIEW_MIN * 2.0)
                .hint_text("~/work/decisions"),
        );
        res.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::accesskit::Role::MultilineTextInput,
                true,
                "Reference repos",
            )
        });
        if res.changed() {
            self.state.drafts.insert("refs".into(), text.clone());
        }
        if res.lost_focus() {
            if text.trim() != saved.trim() {
                asks.push(ToolAsk::Repos {
                    key: "refs".into(),
                    body: json!({"do": "refs.save", "text": text}),
                });
            } else {
                self.state.drafts.remove("refs");
            }
        }
        toolparts::said(ui, self.state.presses.said("refs").filter(|said| !said.ok));
    }

    /// Each reference repo with its line, and Fetch now.
    pub fn refs(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(view) = self.state.feed.answer.clone() else {
            self.unread(ui);
            return;
        };
        let t = theme::tokens(ui.ctx());
        for row in &view.refs.rows {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(&row.name)
                        .font(theme::semibold(theme::BODY))
                        .color(t.text),
                )
                .on_hover_text(&row.path);
                let colour = if row.bad { t.red } else { t.muted };
                ui.label(RichText::new(&row.line).color(colour));
            });
        }
        if view.refs.rows.is_empty() {
            toolparts::muted(ui, "No reference repos saved above.");
            return;
        }
        ui.add_space(theme::ROW_GAP);
        let fetching = self.state.presses.is_flying("refs fetch");
        if ui
            .add_enabled(
                !fetching,
                egui::Button::new(if fetching { "Fetching…" } else { "Fetch now" }),
            )
            .on_hover_text("git fetch each one now; nothing else changes there")
            .clicked()
        {
            asks.push(ToolAsk::Repos {
                key: "refs fetch".into(),
                body: json!({"do": "refs.fetch"}),
            });
        }
        toolparts::said(ui, self.state.presses.said("refs fetch"));
    }
}
