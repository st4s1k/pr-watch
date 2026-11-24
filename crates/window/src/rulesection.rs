// Settings › Repos & rules, drawn (the rules and what they give): the rules by kind, each one a sentence ("In api, PRs by dora get
// Full review · approval auto") with a list for each word you may change, what the check finds on it, Up, Down and Remove, and
// under them the built-in lines; Add rule, which keeps a new one once it says where and what it changes; and the effective
// settings, a table of what every repo and author gets with the rule that decided each cell on hover. A change is a press kept
// at once; a refusal says its rule under the row.
use crate::repostool::{Blank, Cell, Choice, Grid, ReposAnswer, ReposState, RuleDraft, RuleRow};
use crate::toolparts;
use crate::tools::ToolAsk;
use eframe::egui::{self, RichText, Ui};
use egui_extras::Column;
use prw_ui::icons::Icon;
use prw_ui::tables::TableParts;
use prw_ui::theme;
use prw_ui::widgets;
use serde_json::{json, Value};

/// The rules and the grid over their state.
pub struct RulesSection<'a> {
    pub state: &'a mut ReposState,
}

/// Where a row's pick came from, to say which word it changes.
enum Word {
    Repo(String),
    Who(String),
    Level(String),
    Switch(String, String),
}

fn words_of(choices: &[Choice], value: &str) -> String {
    choices
        .iter()
        .find(|c| c.v == value)
        .or_else(|| choices.iter().find(|c| c.on))
        .map_or(value.to_string(), |c| c.l.clone())
}

fn value_of(choices: &[Choice], words: &str) -> Option<String> {
    choices.iter().find(|c| c.l == words).map(|c| c.v.clone())
}

impl RulesSection<'_> {
    pub fn unread(&self, ui: &mut Ui) {
        match &self.state.feed.failed {
            Some(why) => toolparts::red(ui, why),
            None => toolparts::muted(ui, "Reading…"),
        }
    }

    /// The rules by kind, the built-in lines, and Add rule with the new rule under it.
    pub fn rules(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(view) = self.state.feed.answer.clone() else {
            self.unread(ui);
            return;
        };
        let t = theme::tokens(ui.ctx());
        for group in &view.rules.groups {
            ui.add_space(theme::ROW_GAP);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(&group.title)
                        .font(theme::semibold(theme::BODY))
                        .color(t.text),
                );
                toolparts::muted(ui, &group.line);
            });
            if group.key == "repo" {
                for line in &view.rules.fixed.repos {
                    Self::fixed(
                        ui,
                        &format!("In {}, PRs {} {}", line.name, line.verb, line.level),
                        &line.source,
                    );
                }
            }
            for row in &group.rows {
                self.row(ui, &view, row, asks);
            }
        }
        ui.add_space(theme::ROW_GAP);
        toolparts::muted(ui, "Everyone · the fallback");
        let all = &view.rules.fixed.everyone;
        let mut sentence = format!("PRs {} {}", all.verb, all.level);
        for switch in &all.switches {
            sentence.push_str(&format!(" · {} {}", switch.word, switch.value));
        }
        Self::fixed(ui, &sentence, &all.source);
        ui.add_space(theme::KIT_SECTION_GAP);
        if self.state.new_rule.is_none() && ui.button("+ Add rule").clicked() {
            self.state.new_rule = Some(RuleDraft::default());
        }
        if let Some(draft) = self.state.new_rule.clone() {
            self.draft(ui, &view, draft, asks);
        }
    }

    /// A built-in line: what a repo's Auto review switch or the Automation settings give, from where it comes.
    fn fixed(ui: &mut Ui, sentence: &str, source: &str) {
        ui.horizontal_wrapped(|ui| {
            toolparts::muted(ui, sentence);
            toolparts::muted(ui, &format!("· {source}"));
        });
    }

    /// One rule of the list.
    fn row(&mut self, ui: &mut Ui, view: &ReposAnswer, row: &RuleRow, asks: &mut Vec<ToolAsk>) {
        crate::profile_fn!();
        let key = format!("rule {}", row.n);
        let mut word = None;
        let mut moved = None;
        let mut dropped = false;
        ui.horizontal_wrapped(|ui| {
            let repos = self.repo_list(ui, view, &row.repo, &format!("Repo of rule {}", row.n));
            if let Some(picked) = repos {
                word = Some(Word::Repo(picked));
            }
            toolparts::muted(ui, "PRs by");
            if let Some(who) = self.who(ui, view, &row.who, &format!("rule {} who", row.n), row.n) {
                word = Some(Word::Who(who));
            }
            toolparts::muted(ui, row.verb());
            if let Some(level) = Self::levels(
                ui,
                &row.levels,
                &format!("How PRs of rule {} are reviewed", row.n),
            ) {
                word = Some(Word::Level(level));
            }
            for switch in &row.switches {
                if !row.uses(&switch.key) {
                    continue;
                }
                toolparts::muted(ui, &format!("· {}", switch.label));
                let name = format!("{} of rule {}", switch.label, row.n);
                if let Some(value) = Self::levels(ui, &switch.choices, &name) {
                    word = Some(Word::Switch(switch.key.clone(), value));
                }
            }
            if row.up && widgets::link(ui, "Up", false).clicked() {
                moved = Some("up");
            }
            if row.down && widgets::link(ui, "Down", false).clicked() {
                moved = Some("down");
            }
            if widgets::icon_button(ui, Icon::Cross, &format!("Remove rule {}", row.n), false)
                .clicked()
            {
                dropped = true;
            }
        });
        if let Some(word) = word {
            asks.push(ToolAsk::Repos {
                key: key.clone(),
                body: Self::change(row, word),
            });
        }
        if let Some(dir) = moved {
            asks.push(ToolAsk::Repos {
                key: key.clone(),
                body: json!({"do": "rule.move", "n": row.n, "dir": dir}),
            });
        }
        if dropped {
            asks.push(ToolAsk::Repos {
                key: key.clone(),
                body: json!({"do": "rule.drop", "n": row.n}),
            });
        }
        Self::found(ui, row);
        toolparts::said(ui, self.state.presses.said(&key).filter(|said| !said.ok));
    }

    /// What the check found on a rule: a win is a muted note, anything else a warning.
    fn found(ui: &mut Ui, row: &RuleRow) {
        let t = theme::tokens(ui.ctx());
        for found in &row.found {
            let colour = if found.kind == "wins" {
                t.muted
            } else {
                t.amber
            };
            ui.label(RichText::new(&found.text).small().color(colour));
        }
        if !row.error.is_empty() {
            toolparts::red(ui, &row.error);
        }
    }

    /// The press that sets `word` on `row`, with everything else of the row as it is.
    fn change(row: &RuleRow, word: Word) -> Value {
        let mut draft = RuleDraft {
            repo: row.repo.clone(),
            who: row.who.clone(),
            level: row.level.clone(),
            auto_approve: row.switch("auto_approve").to_string(),
            suggest_conflicts: row.switch("suggest_conflicts").to_string(),
            investigate_checks: row.switch("investigate_checks").to_string(),
        };
        match word {
            Word::Repo(repo) => draft.repo = repo,
            Word::Who(who) => draft.who = who,
            Word::Level(level) => draft.level = level,
            Word::Switch(key, value) => draft.set_switch(&key, value),
        }
        let mut body = draft.press();
        body["n"] = json!(row.n);
        body
    }

    /// The repo of a rule: any repo, or one of the watched ones (the one it names when it is none of them).
    fn repo_list(&self, ui: &mut Ui, view: &ReposAnswer, repo: &str, name: &str) -> Option<String> {
        toolparts::muted(ui, "In");
        let mut options = vec!["any repo".to_string()];
        options.extend(view.rules.repos.iter().cloned());
        if !repo.is_empty() && !view.rules.repos.iter().any(|r| r == repo) {
            options.push(repo.to_string());
        }
        let shown = if repo.is_empty() { "any repo" } else { repo };
        toolparts::pick(ui, name, shown, &options).map(|picked| {
            if picked == "any repo" {
                String::new()
            } else {
                picked
            }
        })
    }

    /// The author of a rule: typed (a login or a group; empty for anyone) or picked from the groups and logins.
    fn who(
        &mut self,
        ui: &mut Ui,
        view: &ReposAnswer,
        who: &str,
        key: &str,
        n: usize,
    ) -> Option<String> {
        let mut changed = toolparts::typed(
            ui,
            &mut self.state.drafts,
            key,
            who,
            "anyone",
            &format!("Author of rule {n}: a login or a group; empty for anyone"),
            theme::KIT_FIELD_WIDTH * 0.8,
        );
        if !view.rules.authors.is_empty() {
            let mut options = vec!["anyone".to_string()];
            options.extend(view.rules.authors.iter().cloned());
            if let Some(picked) = toolparts::pick(
                ui,
                &format!("Pick the author of rule {n}"),
                "pick",
                &options,
            ) {
                self.state.drafts.remove(key);
                changed = Some(if picked == "anyone" {
                    String::new()
                } else {
                    picked
                });
            }
        }
        changed
    }

    /// A list of choices (a level, a switch): the words shown for the one in force; the value picked, when one is.
    fn levels(ui: &mut Ui, choices: &[Choice], name: &str) -> Option<String> {
        let options: Vec<String> = choices.iter().map(|c| c.l.clone()).collect();
        let shown = words_of(choices, "");
        toolparts::pick(ui, name, &shown, &options).and_then(|words| value_of(choices, &words))
    }

    /// The new rule: the same sentence on a draft, kept as a rule once it says where and what it changes.
    fn draft(
        &mut self,
        ui: &mut Ui,
        view: &ReposAnswer,
        mut draft: RuleDraft,
        asks: &mut Vec<ToolAsk>,
    ) {
        let blank: &Blank = &view.rules.blank;
        let mut pressed = false;
        ui.horizontal_wrapped(|ui| {
            if let Some(repo) = self.repo_list(ui, view, &draft.repo, "Repo of the new rule") {
                draft.repo = repo;
                pressed = true;
            }
            toolparts::muted(ui, "PRs by");
            let mut who = draft.who.clone();
            let res = ui.add(
                egui::TextEdit::singleline(&mut who)
                    .hint_text("anyone")
                    .desired_width(theme::KIT_FIELD_WIDTH * 0.8),
            );
            res.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::accesskit::Role::TextInput,
                    true,
                    "Author of the new rule",
                )
            });
            if res.changed() {
                draft.who = who;
            }
            if res.lost_focus() {
                pressed = true;
            }
            let level_words = |value: &str| {
                blank
                    .levels
                    .iter()
                    .find(|c| c.v == value)
                    .map_or("default".to_string(), |c| c.l.clone())
            };
            let options: Vec<String> = blank.levels.iter().map(|c| c.l.clone()).collect();
            if let Some(words) = toolparts::pick(
                ui,
                "How the new rule's PRs are reviewed",
                &level_words(&draft.level),
                &options,
            ) {
                draft.level = value_of(&blank.levels, &words).unwrap_or_default();
                pressed = true;
            }
            for switch in &blank.switches {
                let current = draft.switch(&switch.key).to_string();
                if draft.level == "none"
                    || (switch.key == "auto_approve" && draft.level == "comments")
                {
                    continue;
                }
                toolparts::muted(ui, &format!("· {}", switch.label));
                let shown = switch
                    .choices
                    .iter()
                    .find(|c| c.v == current)
                    .map_or("default".to_string(), |c| c.l.clone());
                let options: Vec<String> = switch.choices.iter().map(|c| c.l.clone()).collect();
                let name = format!("{} of the new rule", switch.label);
                if let Some(words) = toolparts::pick(ui, &name, &shown, &options) {
                    let value = value_of(&switch.choices, &words).unwrap_or_default();
                    draft.set_switch(&switch.key, value);
                    pressed = true;
                }
            }
            if widgets::link(ui, "Discard", false).clicked() {
                self.state.new_rule = None;
                self.state.sent_rule = None;
                pressed = false;
                draft = RuleDraft::default();
            }
        });
        if self.state.new_rule.is_some() {
            if pressed && self.state.sent_rule.as_ref() != Some(&draft) {
                self.state.sent_rule = Some(draft.clone());
                asks.push(ToolAsk::Repos {
                    key: "rule new".into(),
                    body: draft.press(),
                });
            }
            self.state.new_rule = Some(draft);
        }
        toolparts::said(
            ui,
            self.state.presses.said("rule new").filter(|said| !said.ok),
        );
    }

    /// The effective settings: repos down, authors across, each cell the words and tone `prw` gave and the rule that decided it
    /// on hover.
    pub fn grid(&self, ui: &mut Ui) {
        let Some(view) = self.state.feed.answer.as_ref() else {
            self.unread(ui);
            return;
        };
        let grid = &view.grid;
        if grid.repos.is_empty() {
            toolparts::muted(ui, "Watch a repo to see what each author gets.");
            return;
        }
        Self::table(ui, grid);
        ui.add_space(theme::ROW_GAP);
        ui.horizontal_wrapped(|ui| {
            for key in &grid.legend {
                Self::tone_label(ui, &key.tone, &key.word);
            }
            if let Some(note) = &grid.note {
                toolparts::muted(ui, note);
            }
        });
    }

    fn table(ui: &mut Ui, grid: &Grid) {
        let t = theme::tokens(ui.ctx());
        TableParts::inset(ui, |ui| {
            let mut table = TableParts::builder(ui, "effective settings")
                .column(Column::auto().at_least(theme::KIT_TABLE_COL / 2.0));
            for _ in &grid.columns {
                table = table.column(Column::auto().at_least(theme::KIT_TABLE_COL / 2.0));
            }
            table
                .header(TableParts::HEAD_HIGH, |mut header| {
                    header.col(|ui| TableParts::head_cell(ui));
                    for column in &grid.columns {
                        header.col(|ui| {
                            TableParts::head_cell(ui);
                            let name = match column.count {
                                Some(count) => format!("{} {count}", column.name),
                                None => column.name.clone(),
                            };
                            let res = ui.label(RichText::new(name).color(t.muted));
                            if column.members.len() > 1 {
                                res.on_hover_text(column.members.join(", "));
                            }
                        });
                    }
                })
                .body(|mut body| {
                    for (at, repo) in grid.repos.iter().enumerate() {
                        body.row(TableParts::ROW_HIGH, |mut row| {
                            row.col(|ui| {
                                ui.label(RichText::new(repo).font(theme::semibold(theme::BODY)));
                            });
                            for cell in grid.cells.get(at).into_iter().flatten() {
                                row.col(|ui| Self::cell(ui, repo, cell));
                            }
                        });
                    }
                });
        });
    }

    fn cell(ui: &mut Ui, repo: &str, cell: &Cell) {
        let res = Self::tone_label(ui, &cell.tone, &cell.label);
        res.on_hover_ui(|ui| {
            ui.set_max_width(360.0);
            ui.label(format!("{} · {repo}", cell.place));
            ui.label(&cell.decided);
            if !cell.over.is_empty() {
                toolparts::muted(ui, &cell.over);
            }
        });
    }

    /// Words in the colour of a tone: green for a full review, blue for comments only, dim for the rest.
    fn tone_label(ui: &mut Ui, tone: &str, words: &str) -> egui::Response {
        let t = theme::tokens(ui.ctx());
        let colour = match tone {
            "full" => t.green,
            "comments" => t.blue,
            _ => t.dim,
        };
        ui.label(RichText::new(words).color(colour))
    }
}
