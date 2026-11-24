// Settings › Claude Code, drawn: each switch with the line `prw` says under it and its "How it works"; Your instructions as a
// list (where it applies, its kind, what it says, Edit and Remove) with an editor opening in the row's place and Add a file,
// Add a skill and Add text under it; Permission rules with Add them for me; and the skill pick of Start in my session. A press
// is asked of `prw`, which answers with the list as it stands, so the window shows what is kept and nothing else.
use crate::claudetool::{ClaudeState, Editor, How, Instruction, FIRST_HOW};
use crate::folds::Folds;
use crate::toolparts;
use crate::tools::ToolAsk;
use eframe::egui::{self, RichText, TextEdit, Ui};
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};

/// What never runs, whatever an instruction says: the hover of the line under the list.
const NEVER: &str =
    "Never, whatever these say: merge, push to main or another branch, work in your checkout. A guard refuses those commands.";

/// The kinds an instruction may be, as "Add a file", "Add a skill", "Add text".
const KINDS: [(&str, &str); 3] = [
    ("file", "Add a file"),
    ("skill", "Add a skill"),
    ("text", "Add text"),
];

/// Claude Code's tools, drawn over their state.
pub struct ClaudeSection<'a> {
    pub state: &'a mut ClaudeState,
    pub folds: &'a mut Folds,
}

impl ClaudeSection<'_> {
    /// One of the three switches: it, its line and its "How it works".
    pub fn switch(&mut self, ui: &mut Ui, which: &str, name: &str, asks: &mut Vec<ToolAsk>) {
        let Some(switch) = self
            .state
            .feed
            .answer
            .as_ref()
            .and_then(|answer| answer.switch(which))
            .cloned()
        else {
            self.unread(ui);
            return;
        };
        let key = format!("switch {which}");
        ui.horizontal(|ui| {
            let mut on = switch.on;
            ui.add_enabled_ui(!self.state.presses.is_flying(&key), |ui| {
                if widgets::switch(ui, &mut on, name).changed() {
                    asks.push(ToolAsk::ClaudeSwitch {
                        which: which.to_string(),
                        on,
                    });
                }
            });
            toolparts::muted(ui, &switch.status);
        });
        toolparts::said(ui, self.state.presses.said(&key).filter(|said| !said.ok));
        if let Some(done) = self
            .state
            .done
            .as_ref()
            .filter(|_| switch.on || !switch.how.is_empty())
        {
            ui.add_space(theme::ROW_GAP);
            toolparts::muted(ui, done);
        }
        if !switch.how.is_empty() {
            ui.add_space(theme::ROW_GAP);
            self.how(ui, which, &switch.how, asks);
        }
    }

    /// "How it works": the skill (a list when the switch has several), its steps and what applies throughout.
    fn how(&mut self, ui: &mut Ui, which: &str, skills: &[String], asks: &mut Vec<ToolAsk>) {
        let fold = format!("claude how {which}");
        let was = self.folds.open(&fold, false);
        let mut open = was;
        widgets::fold_header(ui, "How it works", "", FoldNote::default(), None, &mut open);
        if open != was {
            self.folds.keep(&fold, open);
        }
        if !open {
            return;
        }
        let shown = self
            .state
            .how
            .as_ref()
            .map(|(name, _)| name.clone())
            .filter(|name| skills.contains(name))
            .or_else(|| skills.iter().find(|name| *name == FIRST_HOW).cloned())
            .or_else(|| skills.first().cloned())
            .unwrap_or_default();
        if skills.len() > 1 {
            if let Some(picked) = toolparts::pick(ui, &format!("Skill, {which}"), &shown, skills) {
                asks.push(ToolAsk::ClaudeHow(picked));
            }
        }
        if self
            .state
            .how
            .as_ref()
            .is_none_or(|(name, _)| *name != shown)
        {
            asks.push(ToolAsk::ClaudeHow(shown.clone()));
            return;
        }
        let Some((_, feed)) = self.state.how.as_ref() else {
            return;
        };
        match (&feed.answer, &feed.failed) {
            (Some(how), _) => Self::panel(ui, how),
            (None, Some(why)) => toolparts::red(ui, why),
            (None, None) => toolparts::muted(ui, "Reading…"),
        }
        ui.horizontal(|ui| {
            if widgets::link(ui, "Open SKILL.md", false).clicked() {
                asks.push(ToolAsk::ClaudeReveal(shown.clone()));
            }
        });
        toolparts::said(ui, self.state.presses.said("reveal"));
    }

    /// The panel of one skill: its about line, a fold for each step and each rule that applies throughout.
    fn panel(ui: &mut Ui, how: &How) {
        toolparts::muted(ui, &how.about);
        for part in &how.steps {
            Self::part(ui, &how.name, part);
        }
        if !how.throughout.is_empty() {
            ui.add_space(theme::ROW_GAP);
            toolparts::muted(ui, "Throughout");
            for part in &how.throughout {
                Self::part(ui, &how.name, part);
            }
        }
        if how.edited {
            toolparts::muted(ui, "Your copy differs from the release's.");
        }
    }

    fn part(ui: &mut Ui, name: &str, part: &crate::claudetool::HowPart) {
        let t = theme::tokens(ui.ctx());
        let title = RichText::new(&part.label)
            .font(theme::semibold(theme::BODY))
            .color(t.text);
        egui::CollapsingHeader::new(title)
            .id_salt((name, &part.label))
            .show(ui, |ui| {
                if !part.gist.is_empty() {
                    toolparts::muted(ui, &part.gist);
                }
                ui.add(egui::Label::new(RichText::new(&part.text).color(t.text)).wrap());
            });
    }

    /// Your instructions: the list, the editor, the Add buttons and the line about what these may never do.
    pub fn instructions(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(listed) = self
            .state
            .feed
            .answer
            .as_ref()
            .map(|answer| answer.instructions.clone())
        else {
            self.unread(ui);
            return;
        };
        let t = theme::tokens(ui.ctx());
        let editing = self.state.editor.as_ref().and_then(|e| e.id);
        for item in &listed.items {
            if editing == Some(item.id) {
                self.editor(ui, &listed.skills, Some(item), asks);
            } else {
                self.row(ui, item, asks);
            }
        }
        if self.state.editor.as_ref().is_some_and(|e| e.id.is_none()) {
            self.editor(ui, &listed.skills, None, asks);
        }
        if listed.items.is_empty() && self.state.editor.is_none() {
            toolparts::muted(ui, "None yet.");
        }
        ui.add_space(theme::ROW_GAP);
        ui.horizontal_wrapped(|ui| {
            for (kind, words) in KINDS {
                if ui.button(words).clicked() {
                    self.state.editor = Some(Editor {
                        id: None,
                        kind: kind.into(),
                        place: String::new(),
                        value: listed
                            .skills
                            .first()
                            .filter(|_| kind == "skill")
                            .cloned()
                            .unwrap_or_default(),
                    });
                }
            }
        });
        ui.add_space(theme::ROW_GAP);
        ui.label(RichText::new("What these may never do").color(t.muted))
            .on_hover_text(NEVER);
        toolparts::said(
            ui,
            self.state
                .presses
                .said("instruction")
                .filter(|said| !said.ok),
        );
    }

    /// One instruction: where it applies, its kind, what it says (red with its reason on hover once it is gone), Edit and
    /// Remove, which asks first.
    fn row(&mut self, ui: &mut Ui, item: &Instruction, asks: &mut Vec<ToolAsk>) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            let place =
                RichText::new(&item.words.place).color(if item.watched { t.text } else { t.dim });
            let label = ui.label(place);
            if !item.watched {
                label.on_hover_text("No longer watched: it applies to no start.");
            }
            toolparts::muted(ui, &item.words.kind);
            let shown = if item.gone.is_empty() {
                ui.label(RichText::new(&item.words.shown).color(t.text))
            } else {
                ui.label(RichText::new(&item.words.shown).color(t.red))
                    .on_hover_text(&item.gone)
            };
            drop(shown);
            if widgets::link(ui, "Edit", false).clicked() {
                self.state.editor = Some(Editor {
                    id: Some(item.id),
                    kind: item.kind.clone(),
                    place: item.place.clone(),
                    value: item.editable().to_string(),
                });
            }
            if self.state.removing != Some(item.id) && widgets::stop_link(ui, "Remove").clicked() {
                self.state.removing = Some(item.id);
            }
        });
        if self.state.removing == Some(item.id) {
            let sub = if item.kind == "text" {
                "It goes from every start and its text file is deleted."
            } else {
                "It goes from every start; the file or skill itself stays."
            };
            match toolparts::confirm(
                ui,
                &format!("Remove this instruction? {sub}"),
                "Remove for good",
            ) {
                toolparts::Answer::Yes => asks.push(ToolAsk::ClaudeRemove(item.id)),
                toolparts::Answer::No => self.state.removing = None,
                toolparts::Answer::Waiting => {}
            }
        }
    }

    /// The editor: where (a list), the value (a file's path, a skill from a list, or a text), Save and Cancel.
    fn editor(
        &mut self,
        ui: &mut Ui,
        skills: &[String],
        item: Option<&Instruction>,
        asks: &mut Vec<ToolAsk>,
    ) {
        let Some(mut editor) = self.state.editor.clone() else {
            return;
        };
        let places = item.map_or_else(
            || {
                self.state
                    .feed
                    .answer
                    .as_ref()
                    .map(|a| a.instructions.repos.clone())
                    .unwrap_or_default()
            },
            |item| {
                item.words
                    .places
                    .iter()
                    .skip(1)
                    .map(|place| place.v.clone())
                    .collect()
            },
        );
        let mut options = vec!["Every repo".to_string()];
        options.extend(places.iter().cloned());
        if !editor.place.is_empty() && !places.contains(&editor.place) {
            options.push(format!("{} · not watched", editor.place));
        }
        let shown = if editor.place.is_empty() {
            "Every repo".to_string()
        } else if places.contains(&editor.place) {
            editor.place.clone()
        } else {
            format!("{} · not watched", editor.place)
        };
        let mut save = false;
        let mut cancel = false;
        ui.horizontal_wrapped(|ui| {
            if let Some(picked) = toolparts::pick(ui, "Where", &shown, &options) {
                editor.place = if picked == "Every repo" {
                    String::new()
                } else {
                    picked.trim_end_matches(" · not watched").to_string()
                };
            }
            let kind = editor.kind.clone();
            if kind == "text" {
                ui.add(
                    TextEdit::multiline(&mut editor.value)
                        .desired_rows(3)
                        .desired_width(theme::KIT_PREVIEW_MIN)
                        .hint_text("Text"),
                )
                .widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::accesskit::Role::MultilineTextInput,
                        true,
                        "Text",
                    )
                });
            } else if kind == "skill" && skills.is_empty() {
                toolparts::muted(ui, "No skill installed in ~/.claude/skills");
            } else if kind == "skill" {
                if let Some(picked) = toolparts::pick(ui, "Skill", &editor.value, skills) {
                    editor.value = picked;
                }
            } else {
                ui.add(
                    TextEdit::singleline(&mut editor.value)
                        .desired_width(theme::KIT_PREVIEW_MIN)
                        .hint_text("~/Notes/coding-rules.md"),
                )
                .widget_info(|| {
                    egui::WidgetInfo::labeled(egui::accesskit::Role::TextInput, true, "File")
                });
            }
            save = widgets::main_button(ui, "Save").clicked();
            cancel = widgets::link(ui, "Cancel", false).clicked();
        });
        if save {
            asks.push(ToolAsk::ClaudeSave(editor.clone()));
        }
        self.state.editor = if cancel { None } else { Some(editor) };
    }

    /// Permission rules: the rule `prw` would add, and Add them for me.
    pub fn permission_rules(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(rules) = self.state.feed.answer.as_ref().map(|a| a.rules.clone()) else {
            self.unread(ui);
            return;
        };
        for rule in &rules {
            ui.add(egui::Label::new(RichText::new(rule).monospace()).selectable(true));
        }
        ui.add_space(theme::ROW_GAP);
        let adding = self.state.presses.is_flying("rules");
        if ui
            .add_enabled(
                !adding,
                egui::Button::new(if adding {
                    "Adding…"
                } else {
                    "Add them for me"
                }),
            )
            .clicked()
        {
            asks.push(ToolAsk::ClaudeRules);
        }
        toolparts::said(ui, self.state.presses.said("rules"));
    }

    /// The skill Start in my session opens, picked from a list and kept at once.
    pub fn mine(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(mine) = self
            .state
            .feed
            .answer
            .as_ref()
            .map(|answer| answer.instructions.mine.clone())
        else {
            self.unread(ui);
            return;
        };
        let words = |value: &str| {
            mine.choices
                .iter()
                .find(|[kept, _]| kept == value)
                .map_or(value.to_string(), |[_, words]| words.clone())
        };
        let options: Vec<String> = mine
            .choices
            .iter()
            .map(|[_, words]| words.clone())
            .collect();
        if let Some(picked) = toolparts::pick(
            ui,
            "Skill for Start in my session",
            &words(&mine.skill),
            &options,
        ) {
            if let Some([value, _]) = mine.choices.iter().find(|[_, words]| *words == picked) {
                asks.push(ToolAsk::MinePick(value.clone()));
            }
        }
        let refused = self
            .state
            .presses
            .said("mine")
            .filter(|said| !said.ok)
            .cloned();
        match refused {
            Some(said) => toolparts::said(ui, Some(&said)),
            None if !mine.said.is_empty() => {
                ui.add_space(theme::ROW_GAP);
                toolparts::red(ui, &mine.said);
            }
            None => {}
        }
    }

    /// While Claude Code's list is not in: why the read failed, or that it reads.
    fn unread(&self, ui: &mut Ui) {
        match &self.state.feed.failed {
            Some(why) => toolparts::red(ui, why),
            None => toolparts::muted(ui, "Reading…"),
        }
    }
}
