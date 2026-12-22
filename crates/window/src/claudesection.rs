use crate::claudetool::{
    ClaudeState, Editor, EditorKey, How, Instruction, Instructions, LearnedEditor, LearnedFile,
    FIRST_HOW,
};
use crate::folds::Folds;
use crate::toolparts;
use crate::tools::ToolAsk;
use eframe::egui::{self, RichText, TextEdit, Ui};
use prw_ui::controls;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};

const NEVER: &str =
    "Never, whatever these say: merge, push to main or another branch, work in your checkout. A guard refuses those commands.";

const NOT_SAVED: &str = "Not saved";

const KINDS: [(&str, &str); 3] = [
    ("file", "Add a file"),
    ("skill", "Add a skill"),
    ("text", "Add text"),
];

pub struct ClaudeSection<'a> {
    pub state: &'a mut ClaudeState,
    pub folds: &'a mut Folds,
}

impl ClaudeSection<'_> {
    pub fn switch(&mut self, ui: &mut Ui, which: &str, name: &str, asks: &mut Vec<ToolAsk>) {
        let answer = self.state.feed.answer.clone();
        let Some(switch) = answer.as_deref().and_then(|answer| answer.switch(which)) else {
            self.unread(ui);
            return;
        };
        let key = format!("switch {which}");
        ui.horizontal(|ui| {
            let mut on = switch.on;
            ui.add_enabled_ui(!self.state.switches.is_flying(&key), |ui| {
                let res = controls::checkbox(ui, &mut on, "");
                res.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::accesskit::Role::CheckBox,
                        ui.is_enabled(),
                        on,
                        name,
                    )
                });
                if res.changed() {
                    asks.push(ToolAsk::ClaudeSwitch {
                        which: which.to_string(),
                        on,
                    });
                }
            });
            let status = RichText::new(&switch.status).color(theme::tokens(ui.ctx()).muted);
            ui.add(egui::Label::new(status).wrap());
        });
        toolparts::said(ui, self.state.switches.said(&key).filter(|said| !said.ok));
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

    fn how(&mut self, ui: &mut Ui, which: &str, skills: &[String], asks: &mut Vec<ToolAsk>) {
        let fold = Folds::how(which);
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
        toolparts::said(ui, self.state.action_presses.said("reveal"));
    }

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
            .icon(|ui, openness, head| widgets::caret(ui, head.rect.center(), openness > 0.5))
            .show(ui, |ui| {
                if !part.gist.is_empty() {
                    toolparts::muted(ui, &part.gist);
                }
                ui.add(egui::Label::new(RichText::new(&part.text).color(t.text)).wrap());
            });
    }

    pub fn instructions(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(answer) = self.state.feed.answer.clone() else {
            self.unread(ui);
            return;
        };
        let listed = &answer.instructions;
        let editing = self.state.editor.draft().and_then(|e| e.id);
        for item in &listed.items {
            if editing == Some(item.id) {
                self.editor(ui, listed, Some(item), asks);
            } else {
                self.row(ui, item, asks);
            }
        }
        if self.state.editor.draft().is_some_and(|e| e.id.is_none()) {
            self.editor(ui, listed, None, asks);
        }
        let editing_learned = self
            .state
            .learned_editor
            .draft()
            .map(|editor| editor.scope.clone());
        for learned in &listed.learned {
            if editing_learned.as_deref() == Some(learned.scope.as_str()) {
                self.learned_editor(ui, learned, asks);
            } else {
                self.learned_row(ui, learned, asks);
            }
        }
        if listed.items.is_empty()
            && listed.learned.is_empty()
            && self.state.editor.draft().is_none()
        {
            toolparts::muted(
                ui,
                "No instructions yet: add a file, a skill or a text below.",
            );
        }
        ui.add_space(theme::ROW_GAP);
        ui.horizontal_wrapped(|ui| {
            for (kind, words) in KINDS {
                if widgets::link(ui, words, false).clicked() {
                    self.state.editor.open(Editor::adding(kind, listed));
                }
                if self
                    .state
                    .editor
                    .unsaved(&EditorKey::New { kind: kind.into() })
                    .is_some()
                {
                    toolparts::red(ui, NOT_SAVED);
                }
            }
        });
        ui.add_space(theme::ROW_GAP);
        let fold = Folds::never();
        let was = self.folds.open(&fold, false);
        let mut open = was;
        widgets::fold_header(
            ui,
            "What these may never do",
            "",
            FoldNote::default(),
            None,
            &mut open,
        );
        if open != was {
            self.folds.keep(&fold, open);
        }
        if open {
            toolparts::muted(ui, NEVER);
        }
        toolparts::said(
            ui,
            self.state
                .instruction_said("instruction")
                .filter(|said| !said.ok),
        );
        toolparts::said(
            ui,
            self.state
                .instruction_said("instruction remove")
                .filter(|said| !said.ok),
        );
        toolparts::said(
            ui,
            self.state
                .instruction_said("learned")
                .filter(|said| !said.ok),
        );
        toolparts::said(
            ui,
            self.state
                .instruction_said("learned remove")
                .filter(|said| !said.ok),
        );
    }

    fn learned_row(&mut self, ui: &mut Ui, learned: &LearnedFile, asks: &mut Vec<ToolAsk>) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let first_line = learned
            .text
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or("Learned rules");
        let meta = if learned.steps.is_empty() {
            format!("Learned · {}", learned.count)
        } else {
            format!("Learned · {} ({})", learned.steps, learned.count)
        };
        ui.horizontal_wrapped(|ui| {
            let place =
                RichText::new(&learned.place).color(if learned.watched { t.text } else { t.faint });
            let label = ui.label(place);
            if !learned.watched {
                label.on_hover_text("No longer watched: it applies to no start.");
            }
            toolparts::muted(ui, &meta);
            ui.label(RichText::new(first_line).color(t.text));
            if self.state.learned_editor.unsaved(&learned.scope).is_some() {
                toolparts::red(ui, NOT_SAVED);
            }
            if widgets::link(ui, "Edit", false).clicked() {
                self.state.learned_editor.open(LearnedEditor::on(learned));
            }
            if self.state.removing_learned.as_deref() != Some(learned.scope.as_str())
                && widgets::stop_link(ui, "Remove").clicked()
            {
                self.state.removing_learned = Some(learned.scope.clone());
            }
        });
        if self.state.removing_learned.as_deref() == Some(learned.scope.as_str()) {
            let question = format!(
                "Remove learned rules for {}? They go from every start.",
                learned.place
            );
            match toolparts::confirm_remove(ui, &question) {
                toolparts::Answer::Yes => asks.push(ToolAsk::LearnedRemove(learned.scope.clone())),
                toolparts::Answer::No => self.state.removing_learned = None,
                toolparts::Answer::Waiting => {}
            }
        }
    }

    fn learned_editor(&mut self, ui: &mut Ui, learned: &LearnedFile, asks: &mut Vec<ToolAsk>) {
        let Some(mut editor) = self.state.learned_editor.draft().cloned() else {
            return;
        };
        let mut save = false;
        let mut cancel = false;
        ui.horizontal_wrapped(|ui| {
            toolparts::muted(ui, &learned.place);
            ui.add(
                TextEdit::multiline(&mut editor.text)
                    .desired_rows(4)
                    .desired_width(theme::KIT_PREVIEW_MIN)
                    .hint_text("- Rule"),
            )
            .widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::accesskit::Role::MultilineTextInput,
                    true,
                    "Learned rules",
                )
            });
            save = widgets::main_button(ui, "Save").clicked();
            cancel = widgets::link(ui, "Cancel", false).clicked();
        });
        if save {
            asks.push(ToolAsk::LearnedSave {
                scope: editor.scope.clone(),
                text: editor.text.clone(),
            });
        }
        if cancel {
            self.state.learned_editor.close();
        } else {
            self.state.learned_editor.type_in(editor);
        }
    }

    fn row(&mut self, ui: &mut Ui, item: &Instruction, asks: &mut Vec<ToolAsk>) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            let place =
                RichText::new(&item.words.place).color(if item.watched { t.text } else { t.faint });
            let label = ui.label(place);
            if !item.watched {
                label.on_hover_text("No longer watched: it applies to no start.");
            }
            toolparts::muted(ui, &item.words.kind);
            let shown = ui.label(RichText::new(&item.words.shown).color(t.text));
            if !item.gone.is_empty() {
                shown.on_hover_text(&item.gone);
                toolparts::red(ui, "file gone");
            }
            if self
                .state
                .editor
                .unsaved(&EditorKey::Listed(item.id))
                .is_some()
            {
                toolparts::red(ui, NOT_SAVED);
            }
            if widgets::link(ui, "Edit", false).clicked() {
                self.state.editor.open(Editor::on(item));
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
            match toolparts::confirm_remove(ui, &format!("Remove this instruction? {sub}")) {
                toolparts::Answer::Yes => asks.push(ToolAsk::ClaudeRemove(item.id)),
                toolparts::Answer::No => self.state.removing = None,
                toolparts::Answer::Waiting => {}
            }
        }
    }

    fn editor(
        &mut self,
        ui: &mut Ui,
        listed: &Instructions,
        item: Option<&Instruction>,
        asks: &mut Vec<ToolAsk>,
    ) {
        let Some(mut editor) = self.state.editor.draft().cloned() else {
            return;
        };
        let skills = &listed.skills;
        let places: Vec<&str> = item.map_or_else(
            || listed.repos.iter().map(String::as_str).collect(),
            |item| {
                item.words
                    .places
                    .iter()
                    .skip(1)
                    .map(|place| place.v.as_str())
                    .collect()
            },
        );
        let odd = (!editor.place.is_empty() && !places.iter().any(|place| *place == editor.place))
            .then(|| format!("{} · not watched", editor.place));
        let mut options = vec!["Every repo"];
        options.extend(&places);
        options.extend(odd.as_deref());
        let shown = match &odd {
            Some(odd) => odd.clone(),
            None if editor.place.is_empty() => "Every repo".to_string(),
            None => editor.place.clone(),
        };
        let mut save = false;
        let mut cancel = false;
        let no_skill = editor.kind == "skill" && skills.is_empty();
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
            } else if kind == "skill" {
                let picked = (!no_skill)
                    .then(|| toolparts::pick(ui, "Skill", &editor.value, skills))
                    .flatten();
                if let Some(picked) = picked {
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
            save = ui
                .add_enabled_ui(!no_skill && !self.state.is_saving(), |ui| {
                    widgets::main_button(ui, "Save")
                })
                .inner
                .clicked();
            cancel = widgets::link(ui, "Cancel", false).clicked();
        });
        if no_skill {
            toolparts::muted(ui, "No skill installed: put one in ~/.claude/skills first.");
        }
        if save {
            asks.push(ToolAsk::ClaudeSave(editor.clone()));
        }
        if cancel {
            self.state.editor.close();
        } else {
            self.state.editor.type_in(editor);
        }
    }

    pub fn permission_rules(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(answer) = self.state.feed.answer.clone() else {
            self.unread(ui);
            return;
        };
        for rule in &answer.rules {
            ui.add(egui::Label::new(RichText::new(rule).monospace()).selectable(true));
        }
        ui.add_space(theme::ROW_GAP);
        let adding = self.state.action_presses.is_flying("rules");
        let words = if adding {
            "Adding…"
        } else {
            "Add them for me"
        };
        if ui
            .add_enabled_ui(!adding, |ui| widgets::main_button(ui, words))
            .inner
            .clicked()
        {
            asks.push(ToolAsk::ClaudeRules);
        }
        toolparts::said(ui, self.state.action_presses.said("rules"));
    }

    pub fn mine(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(answer) = self.state.feed.answer.clone() else {
            self.unread(ui);
            return;
        };
        let mine = &answer.instructions.mine;
        if let Some(picked) = toolparts::pick(
            ui,
            "Skill for Start in my session",
            mine.words_of(&mine.skill),
            &mine.all_words(),
        ) {
            if let Some([value, _]) = mine.choices.iter().find(|[_, words]| *words == picked) {
                asks.push(ToolAsk::MinePick(value.clone()));
            }
        }
        let refused = self
            .state
            .instruction_said("mine")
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

    fn unread(&self, ui: &mut Ui) {
        match &self.state.feed.failed {
            Some(why) => toolparts::red(ui, why),
            None => toolparts::muted(ui, "Reading…"),
        }
    }
}
