use crate::longlist::LongList;
use crate::repostool::{
    Blank, Cell, Choice, FixedLine, Grid, ReposAnswer, ReposState, RuleDraft, RuleGroup, RuleNames,
    RuleRow,
};
use crate::rulecolumns::{RuleCell, RuleColumns, RuleLines, RuleTableKind};
use crate::rulelists::RuleLists;
use crate::toolparts;
use crate::tools::ToolAsk;
use eframe::egui::{self, style::Spacing, IdSalt, RichText, Ui};
use egui_extras::Column;
use prw_answers::repostool::{MoveDir, ReposAct};
use prw_ui::icons::Icon;
use prw_ui::parts::text_width;
use prw_ui::tables::TableParts;
use prw_ui::theme;
use prw_ui::widgets;

pub struct RulesSection<'a> {
    pub state: &'a mut ReposState,
}

enum Word {
    Repo(String),
    Who(String),
    Level(String),
    Switch(String, String),
}

#[derive(Default)]
struct RowEdits<'a> {
    word: Option<(&'a RuleRow, Word)>,
    ask: Option<ToolAsk>,
    moved: Option<(&'a RuleRow, MoveDir)>,
    dropped: Option<&'a RuleRow>,
}

const NEW_RULE_KEY: &str = "rule new";
const NEW_MARK: &str = "New";
const ANY_REPO: &str = "any repo";

fn group_press_key(group: &str) -> String {
    format!("rule group {group}")
}

fn value_of(choices: &[Choice], words: &str) -> Option<String> {
    choices.iter().find(|c| c.l == words).map(|c| c.v.clone())
}

fn short_of(label: &str) -> &str {
    label
        .strip_prefix("default (")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(label)
}

fn draft_group(draft: &RuleDraft) -> &'static str {
    if !draft.repo.trim().is_empty() && !draft.who.trim().is_empty() {
        "pair"
    } else if !draft.who.trim().is_empty() {
        "authors"
    } else {
        "repo"
    }
}

fn face_of(choice: &Choice) -> &str {
    if choice.v.is_empty() {
        short_of(&choice.l)
    } else {
        &choice.l
    }
}

struct Source<'a> {
    switch: &'a str,
    place: &'a str,
}

impl<'a> Source<'a> {
    fn of(words: &'a str) -> Self {
        let (switch, place) = words.split_once(" · ").unwrap_or((words, words));
        Source { switch, place }
    }
}

struct DraftEdit {
    draft: RuleDraft,
    pressed: bool,
    discard: bool,
}

struct RuleTable<'a> {
    lists: &'a RuleLists<'a>,
    group: &'a RuleGroup,
    labels: &'a [RuleNames],
    blank: &'a Blank,
    lines: &'a RuleLines,
    draft_here: bool,
}

impl RulesSection<'_> {
    pub fn rules(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(view) = self.state.feed.answer.clone() else {
            toolparts::unread(ui, self.state.feed.failed.as_deref());
            return;
        };
        self.state.edits.leave_given_up(ui.ctx());
        let labels = self.state.labels(&view);
        let lists = RuleLists::of(&view);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = theme::TIGHT_GAP;
            ui.add_space(theme::ROW_GAP);
            let no_rules = view.rules.groups.iter().all(|group| group.rows.is_empty());
            let words = if no_rules && self.state.new_rule.is_none() {
                "No rules yet: + Add rule, below, makes the first one."
            } else {
                "Grey values are the default: they come from the rule below. Press one to set it."
            };
            toolparts::muted(ui, words);
            ui.add_space(theme::ROW_GAP);
            let columns = Self::columns(ui, &view.rules.blank, &lists);
            let lines = columns.table(RuleTableKind::Rules);
            let draft_at = self.state.new_rule.as_ref().map(draft_group);
            for (group_at, group) in view.rules.groups.iter().enumerate() {
                Self::band(ui, &group.title, &group.line);
                let draft_here = draft_at.is_some_and(|key| key == group.key);
                self.rule_table(
                    ui,
                    &RuleTable {
                        lists: &lists,
                        group,
                        labels: &labels.rules[group_at],
                        blank: &view.rules.blank,
                        lines: &lines,
                        draft_here,
                    },
                    asks,
                );
                if group.key == "repo" && !view.rules.fixed.repos.is_empty() {
                    ui.add_space(if draft_here {
                        theme::SECTION_GAP
                    } else {
                        theme::ROW_GAP
                    });
                    Self::builtin(ui, &view, &columns);
                }
                ui.add_space(theme::SECTION_GAP);
            }
            Self::everyone_table(ui, &view, &columns);
            ui.add_space(theme::SECTION_BREAK);
            if self.state.new_rule.is_none() && widgets::link(ui, "+ Add rule", false).clicked() {
                self.state.new_rule = Some(RuleDraft::default());
            }
        });
    }

    fn band(ui: &mut Ui, title: &str, line: &str) {
        let t = theme::tokens(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::HEAD_ROW),
            egui::Sense::hover(),
        );
        ui.painter().rect_filled(rect, theme::NO_GAP, t.head);
        let stroke = egui::Stroke::new(theme::KIT_STROKE, t.edge);
        ui.painter().hline(rect.x_range(), rect.top(), stroke);
        ui.painter().hline(rect.x_range(), rect.bottom(), stroke);
        let inside = rect.shrink2(egui::vec2(theme::PAD, theme::NO_GAP));
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(inside)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.label(
                    RichText::new(title)
                        .font(theme::semibold(theme::BODY))
                        .color(t.text),
                );
                if !line.is_empty() {
                    ui.add_space(theme::ROW_GAP);
                    ui.add(egui::Label::new(RichText::new(line).color(t.muted)).truncate());
                }
            },
        );
    }

    fn columns(ui: &Ui, blank: &Blank, lists: &RuleLists<'_>) -> RuleColumns {
        let mut spacing = ui.spacing().clone();
        Self::tighten(&mut spacing);
        let new_repo = RuleCell::Repo.inset()
            + text_width(ui.ctx(), NEW_MARK, theme::regular(theme::BODY)).ceil()
            + spacing.item_spacing.x
            + toolparts::pick_width(ui.ctx(), &spacing, lists.repos.iter().copied());
        let levels = blank.levels.iter().map(face_of);
        let switches = blank.switches.iter().flat_map(|switch| &switch.choices);
        RuleColumns::of(ui, new_repo, levels, switches.map(face_of))
    }

    fn tighten(spacing: &mut Spacing) {
        spacing.button_padding.x = theme::TIGHT_GAP;
        spacing.icon_spacing = theme::TIGHT_GAP;
    }

    fn face(ui: &mut Ui, choices: &[Choice], name: &str) -> Option<String> {
        let t = theme::tokens(ui.ctx());
        let on = choices
            .iter()
            .find(|c| c.on)
            .or_else(|| choices.iter().find(|c| c.v.is_empty()))?;
        let fallback = on.v.is_empty();
        let shown = face_of(on);
        ui.scope(|ui| {
            if fallback {
                ui.visuals_mut().override_text_color = Some(t.muted);
            }
            toolparts::pick_fitted(ui, name, &on.l, shown, choices)
                .and_then(|words| value_of(choices, &words))
        })
        .inner
    }

    fn fact(ui: &mut Ui, cell: RuleCell, words: &str, colour: egui::Color32) {
        ui.add_space(cell.inset());
        ui.label(RichText::new(words).color(colour));
    }

    fn none(ui: &mut Ui, cell: RuleCell) {
        Self::fact(ui, cell, "–", theme::tokens(ui.ctx()).faint);
    }

    fn everyone_table(ui: &mut Ui, view: &ReposAnswer, columns: &RuleColumns) {
        let t = theme::tokens(ui.ctx());
        let all = &view.rules.fixed.everyone;
        Self::band(ui, "Everyone", "the fallback");
        let lines = columns.table(RuleTableKind::Everyone);
        lines.show(ui, "everyone-head", |ui, lines| {
            lines.row(ui, "everyone-row", None, |ui, cell| match cell {
                RuleCell::Repo => Self::fact(ui, cell, ANY_REPO, t.muted),
                RuleCell::Author => Self::fact(ui, cell, "anyone", t.muted),
                RuleCell::Review => Self::fact(ui, cell, &all.level, t.text),
                RuleCell::Switch(column) => {
                    if let Some(switch) = all.switches.get(column.at()) {
                        Self::fact(ui, cell, &switch.value, t.text);
                    }
                }
                RuleCell::From => toolparts::whole_on_hover(ui, &all.source, |ui| {
                    Self::fact(ui, cell, Source::of(&all.source).place, t.muted);
                }),
                RuleCell::AutoReview | RuleCell::Tag | RuleCell::Order | RuleCell::Remove => {}
            });
        });
    }

    fn builtin(ui: &mut Ui, view: &ReposAnswer, columns: &RuleColumns) {
        toolparts::muted(
            ui,
            "Built in: each repo's Auto review switch is the lowest rule of this group.",
        );
        ui.add_space(theme::ROW_GAP);
        let repos = &view.rules.fixed.repos;
        let lines = columns.table(RuleTableKind::BuiltIn);
        lines.show(ui, "builtin-head", |ui, lines| {
            for (at, repo) in repos.iter().enumerate() {
                let start = at == 0
                    || repos[at - 1].level != repo.level
                    || repos[at - 1].source != repo.source;
                if start && at > 0 {
                    RuleLines::divide(ui);
                }
                lines.row(ui, ("builtin-row", at), None, |ui, cell| {
                    Self::builtin_cell(ui, cell, repo, start);
                });
            }
        });
    }

    fn builtin_cell(ui: &mut Ui, cell: RuleCell, repo: &FixedLine, start: bool) {
        let t = theme::tokens(ui.ctx());
        let source = Source::of(&repo.source);
        if !start && cell != RuleCell::Repo {
            return;
        }
        match cell {
            RuleCell::Repo => {
                let bar = if source.switch.ends_with(" on") {
                    t.blue_mark
                } else {
                    t.faint
                };
                TableParts::row_bar(ui, bar);
                ui.add_space(cell.inset());
                ui.label(RichText::new(&repo.name).font(theme::semibold(theme::BODY)));
            }
            RuleCell::AutoReview => {
                if source.switch.ends_with(" on") {
                    Self::fact(ui, cell, "on", t.text);
                } else {
                    Self::fact(ui, cell, "off", t.muted);
                }
            }
            RuleCell::Review => Self::fact(ui, cell, &repo.level, t.text),
            RuleCell::From => Self::fact(ui, cell, source.place, t.muted),
            RuleCell::Author
            | RuleCell::Switch(_)
            | RuleCell::Tag
            | RuleCell::Order
            | RuleCell::Remove => {}
        }
    }

    fn rule_table(&mut self, ui: &mut Ui, table: &RuleTable<'_>, asks: &mut Vec<ToolAsk>) {
        let group_key = group_press_key(&table.group.key);
        if table.group.rows.is_empty() && !table.draft_here {
            toolparts::said(ui, self.state.presses.said(&group_key).filter(|s| !s.ok));
            return;
        }
        let t = theme::tokens(ui.ctx());
        let mut edits = RowEdits::default();
        let head = ("rules-head", &table.group.key);
        let draft_edit = table.lines.show(ui, head, |ui, lines| {
            let rows = &table.group.rows;
            let saving = self.state.presses.is_flying(&group_key);
            ui.add_enabled_ui(!saving, |ui| {
                LongList::new(("rules", &table.group.key), "Rules", "rule").show(
                    ui,
                    rows.len(),
                    |at| IdSalt::new(rows[at].n),
                    |ui, at| {
                        let row = &rows[at];
                        let key = ("rules-row", &table.group.key, row.n);
                        let tint = (at % 2 == 1).then_some(t.stripe);
                        lines.row(ui, key, tint, |ui, cell| {
                            self.rule_cell(ui, cell, table, at, &group_key, &mut edits);
                        });
                        if !row.error.is_empty() {
                            toolparts::red(ui, &row.error);
                        }
                    },
                );
            });
            self.draft_row(ui, table)
        });
        self.apply_rule_edits(ui, &group_key, edits, draft_edit, asks);
    }

    fn draft_row(&mut self, ui: &mut Ui, table: &RuleTable<'_>) -> Option<DraftEdit> {
        let draft = self.state.new_rule.clone().filter(|_| table.draft_here)?;
        let t = theme::tokens(ui.ctx());
        let tint = (table.group.rows.len() % 2 == 1).then_some(t.stripe);
        let saving = self.state.presses.is_flying(NEW_RULE_KEY);
        let mut edit = DraftEdit {
            draft,
            pressed: false,
            discard: false,
        };
        ui.add_enabled_ui(!saving, |ui| {
            let key = ("rules-draft", &table.group.key);
            table.lines.row(ui, key, tint, |ui, cell| {
                self.draft_cell(ui, cell, table.blank, table.lists, &mut edit);
            });
        });
        ui.horizontal(|ui| Self::fact(ui, RuleCell::Repo, "Pick what it changes", t.amber));
        Some(edit)
    }

    fn rule_cell<'a>(
        &mut self,
        ui: &mut Ui,
        cell: RuleCell,
        table: &RuleTable<'a>,
        at: usize,
        group_key: &str,
        edits: &mut RowEdits<'a>,
    ) {
        let (row, names) = (&table.group.rows[at], &table.labels[at]);
        match cell {
            RuleCell::Repo => {
                ui.add_space(theme::ROW_GAP);
                if let Some(picked) = Self::repo_cell(ui, table.lists, &row.repo, &names.repo) {
                    edits.word = Some((row, Word::Repo(picked)));
                }
            }
            RuleCell::Author => {
                if let Some(ask) = self.who_cell(ui, table.lists, row, names, group_key) {
                    edits.ask = Some(ask);
                }
            }
            RuleCell::Review => {
                if let Some(level) = Self::face(ui, &row.levels, &names.level) {
                    edits.word = Some((row, Word::Level(level)));
                }
            }
            RuleCell::Switch(column) => {
                let own = row.switches.get(column.at());
                let switch = own.zip(names.switches.get(column.at()));
                if let Some((switch, [_, name])) = switch {
                    if !row.uses(&switch.key) {
                        Self::none(ui, cell);
                    } else if let Some(v) = Self::face(ui, &switch.choices, name) {
                        edits.word = Some((row, Word::Switch(switch.key.clone(), v)));
                    }
                }
            }
            RuleCell::Tag => Self::tag_cell(ui, row),
            RuleCell::Order => Self::order_cell(ui, row, names, &mut edits.moved),
            RuleCell::Remove => {
                if widgets::icon_button(ui, Icon::Cross, &names.remove, false).clicked() {
                    edits.dropped = Some(row);
                }
            }
            RuleCell::AutoReview | RuleCell::From => {}
        }
    }

    fn repo_cell(ui: &mut Ui, lists: &RuleLists, repo: &str, name: &str) -> Option<String> {
        let t = theme::tokens(ui.ctx());
        let options = lists.repo_options(repo);
        let shown = if repo.is_empty() { ANY_REPO } else { repo };
        ui.scope(|ui| {
            if repo.is_empty() {
                ui.visuals_mut().override_text_color = Some(t.muted);
            }
            toolparts::pick_fitted(ui, name, shown, shown, &options).map(|p| {
                if p == ANY_REPO {
                    String::new()
                } else {
                    p
                }
            })
        })
        .inner
    }

    fn who_pick(ui: &mut Ui, lists: &RuleLists, pick_name: &str) -> Option<String> {
        if !lists.has_authors() {
            return None;
        }
        ui.scope(|ui| {
            ui.spacing_mut().button_padding.x = theme::TIGHT_GAP;
            ui.spacing_mut().icon_spacing = theme::NO_GAP;
            ui.spacing_mut().interact_size.x = theme::CARET;
            toolparts::pick(ui, pick_name, "", &lists.authors).map(|picked| {
                if picked == "anyone" {
                    String::new()
                } else {
                    picked
                }
            })
        })
        .inner
    }

    fn who_cell(
        &mut self,
        ui: &mut Ui,
        lists: &RuleLists,
        row: &RuleRow,
        names: &RuleNames,
        group_key: &str,
    ) -> Option<ToolAsk> {
        let row_for_ask = row.clone();
        let key_for_ask = group_key.to_string();
        let shown = self.state.drafts.get(&names.who_key).unwrap_or(&row.who);
        let wide = text_width(ui.ctx(), shown, theme::regular(theme::BODY));
        let is_cut = wide > theme::RULE_AUTHOR_FIELD - 2.0 * theme::PAD;
        let whole = if is_cut { shown.clone() } else { String::new() };
        let mut ask = toolparts::whole_on_hover(ui, &whole, |ui| {
            toolparts::typed(
                ui,
                &mut self.state.drafts,
                &mut self.state.edits,
                [&names.who_key, &row.who, "anyone", &names.who],
                theme::RULE_AUTHOR_FIELD,
                move |who| ToolAsk::Repos {
                    key: key_for_ask,
                    act: Self::change(&row_for_ask, Word::Who(who)),
                },
            )
        });
        if let Some(picked) = Self::who_pick(ui, lists, &names.pick) {
            self.state.drafts.remove(&names.who_key);
            self.state.edits.cancel(&names.who_key);
            ask = Some(ToolAsk::Repos {
                key: group_key.to_string(),
                act: Self::change(row, Word::Who(picked)),
            });
        }
        ask
    }

    fn tag_cell(ui: &mut Ui, row: &RuleRow) {
        let t = theme::tokens(ui.ctx());
        let wins: Vec<&str> = row
            .found
            .iter()
            .filter(|f| f.kind == "wins")
            .map(|f| f.text.as_str())
            .collect();
        if let Some(odd) = row.found.iter().find(|f| f.kind != "wins") {
            let name = match odd.kind.as_str() {
                "never" => "never applies",
                "nothing" => "no effect",
                _ => "disagrees",
            };
            let label = ui.add(
                egui::Label::new(RichText::new(name).small().color(t.amber))
                    .sense(egui::Sense::hover()),
            );
            widgets::tooltip(label, &odd.text);
        } else if !wins.is_empty() {
            ui.add(
                egui::Label::new(
                    RichText::new(format!("wins over {}", wins.len()))
                        .small()
                        .color(t.muted),
                )
                .sense(egui::Sense::hover()),
            )
            .on_hover_ui(|ui| {
                for w in &wins {
                    toolparts::muted(ui, *w);
                }
            });
        }
    }

    fn order_cell<'a>(
        ui: &mut Ui,
        row: &'a RuleRow,
        names: &'a RuleNames,
        moved: &mut Option<(&'a RuleRow, MoveDir)>,
    ) {
        ui.spacing_mut().item_spacing.x = theme::NO_GAP;
        if row.up {
            if widgets::icon_button_tip(ui, Icon::ArrowUp, "Up", &names.up, false).clicked() {
                *moved = Some((row, MoveDir::Up));
            }
        } else {
            ui.allocate_exact_size(theme::ICON_BUTTON, egui::Sense::hover());
        }
        if row.down {
            if widgets::icon_button_tip(ui, Icon::ArrowDown, "Down", &names.down, false).clicked() {
                *moved = Some((row, MoveDir::Down));
            }
        } else {
            ui.allocate_exact_size(theme::ICON_BUTTON, egui::Sense::hover());
        }
    }

    fn draft_cell(
        &mut self,
        ui: &mut Ui,
        cell: RuleCell,
        blank: &Blank,
        lists: &RuleLists,
        edit: &mut DraftEdit,
    ) {
        let draft = &mut edit.draft;
        match cell {
            RuleCell::Repo => {
                let t = theme::tokens(ui.ctx());
                ui.add_space(cell.inset());
                ui.label(RichText::new(NEW_MARK).small().color(t.amber));
                Self::tighten(ui.spacing_mut());
                if let Some(repo) = Self::repo_cell(ui, lists, &draft.repo, "Repo of the new rule")
                {
                    draft.repo = repo;
                    edit.pressed = true;
                }
            }
            RuleCell::Author => edit.pressed |= self.draft_who(ui, lists, &mut draft.who),
            RuleCell::Review => {
                let name = "How the new rule's PRs are reviewed";
                if let Some(level) = Self::blank_face(ui, &blank.levels, &draft.level, name) {
                    draft.level = level;
                    edit.pressed = true;
                }
            }
            RuleCell::Switch(column) => {
                let Some(switch) = blank.switches.get(column.at()) else {
                    return;
                };
                let unused = draft.level == "none"
                    || (switch.key == "auto_approve" && draft.level == "comments");
                if unused {
                    Self::none(ui, cell);
                } else if let Some(value) = Self::blank_face(
                    ui,
                    &switch.choices,
                    draft.switch(&switch.key),
                    &format!("{} of the new rule", switch.label),
                ) {
                    draft.set_switch(&switch.key, value);
                    edit.pressed = true;
                }
            }
            RuleCell::Remove => {
                if widgets::icon_button(ui, Icon::Cross, "Discard", false).clicked() {
                    edit.discard = true;
                }
            }
            RuleCell::AutoReview | RuleCell::Tag | RuleCell::From | RuleCell::Order => {}
        }
    }

    fn draft_who(&mut self, ui: &mut Ui, lists: &RuleLists, who: &mut String) -> bool {
        let before = who.clone();
        let res = ui.add(
            prw_ui::controls::field(who)
                .id(egui::Id::unique("new rule author"))
                .hint_text("anyone")
                .desired_width(theme::RULE_AUTHOR_FIELD),
        );
        res.widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(
                egui::accesskit::Role::TextInput,
                ui.is_enabled(),
                "Author of the new rule",
            );
            info.current_text_value = Some(who.clone());
            info
        });
        let mut left = false;
        if res.has_focus() {
            self.state.new_author_before.get_or_insert(before);
        } else if let Some(before) = self.state.new_author_before.take() {
            if toolparts::take_escape(ui, &res) {
                *who = before;
            } else {
                left = res.lost_focus();
            }
        }
        let picked = Self::who_pick(ui, lists, "Pick the author of the new rule");
        let pressed = left || picked.is_some();
        if let Some(picked) = picked {
            *who = picked;
        }
        pressed
    }

    fn blank_face(ui: &mut Ui, choices: &[Choice], current: &str, name: &str) -> Option<String> {
        let t = theme::tokens(ui.ctx());
        let selected = choices
            .iter()
            .find(|c| c.v == current)
            .or_else(|| choices.iter().find(|c| c.v.is_empty()))?;
        let fallback = selected.v.is_empty();
        ui.scope(|ui| {
            if fallback {
                ui.visuals_mut().override_text_color = Some(t.muted);
            }
            toolparts::pick_fitted(ui, name, &selected.l, face_of(selected), choices)
                .and_then(|words| value_of(choices, &words))
        })
        .inner
    }

    fn apply_rule_edits(
        &mut self,
        ui: &mut Ui,
        group_key: &str,
        edits: RowEdits<'_>,
        draft: Option<DraftEdit>,
        asks: &mut Vec<ToolAsk>,
    ) {
        if let Some((row, word)) = edits.word {
            asks.push(ToolAsk::Repos {
                key: group_key.to_string(),
                act: Self::change(row, word),
            });
        }
        if let Some(ask) = edits.ask {
            asks.push(ask);
        }
        if let Some((row, dir)) = edits.moved {
            asks.push(ToolAsk::Repos {
                key: group_key.to_string(),
                act: ReposAct::RuleMove { n: row.n, dir },
            });
        }
        if let Some(row) = edits.dropped {
            asks.push(ToolAsk::Repos {
                key: group_key.to_string(),
                act: ReposAct::RuleDrop { n: row.n },
            });
        }
        let draft_here = draft.is_some();
        if let Some(edit) = draft {
            self.apply_draft(edit, asks);
        }
        toolparts::said(ui, self.state.presses.said(group_key).filter(|s| !s.ok));
        if draft_here {
            toolparts::said(ui, self.state.presses.said(NEW_RULE_KEY).filter(|s| !s.ok));
        }
    }

    fn apply_draft(&mut self, edit: DraftEdit, asks: &mut Vec<ToolAsk>) {
        if edit.discard {
            self.state.new_rule = None;
            self.state.sent_rule = None;
            return;
        }
        if edit.pressed && self.state.sent_rule.as_ref() != Some(&edit.draft) {
            self.state.sent_rule = Some(edit.draft.clone());
            asks.push(ToolAsk::Repos {
                key: NEW_RULE_KEY.into(),
                act: edit.draft.act(None),
            });
        }
        self.state.new_rule = Some(edit.draft);
    }

    fn change(row: &RuleRow, word: Word) -> ReposAct {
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
        draft.act(Some(row.n))
    }

    pub fn grid(&self, ui: &mut Ui) {
        let Some(view) = self.state.feed.answer.as_ref() else {
            toolparts::unread(ui, self.state.feed.failed.as_deref());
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
        toolparts::sideways(ui, "effective settings", theme::NO_GAP, |ui| {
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
                                Some(count) => format!("{} · {count}", column.name),
                                None => column.name.clone(),
                            };
                            let res = ui.label(RichText::new(name).color(t.muted));
                            if column.members.len() > 1 {
                                widgets::tooltip(res, &column.members.join(", "));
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
            ui.set_max_width(theme::UPDATE_WIDTH);
            ui.label(format!("{} · {repo}", cell.place));
            ui.label(&cell.decided);
            if let Some(over) = cell.over.as_deref().filter(|text| !text.is_empty()) {
                toolparts::muted(ui, over);
            }
        });
    }

    fn tone_label(ui: &mut Ui, tone: &str, words: &str) -> egui::Response {
        let t = theme::tokens(ui.ctx());
        let colour = match tone {
            "full" => t.green,
            "comments" => t.blue,
            _ => t.muted,
        };
        ui.label(RichText::new(words).color(colour))
    }
}
