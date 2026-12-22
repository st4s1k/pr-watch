use crate::longlist::LongList;
use crate::repostool::{
    Blank, Cell, Choice, Grid, ReposAnswer, ReposState, RuleDraft, RuleGroup, RuleNames, RuleRow,
};
use crate::rulelists::RuleLists;
use crate::toolparts;
use crate::tools::ToolAsk;
use eframe::egui::{self, IdSalt, RichText, Ui};
use egui_extras::{Column, Size, Strip};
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

struct Head {
    words: &'static str,
    inset: f32,
}

impl Head {
    const fn of(words: &'static str, inset: f32) -> Self {
        Head { words, inset }
    }
}

const RULE_HEADS: [Head; 9] = [
    Head::of("Repo", theme::PAD),
    Head::of("Author", theme::PAD),
    Head::of("Review", theme::ROW_GAP),
    Head::of("Approval", theme::ROW_GAP),
    Head::of("Conflicts", theme::ROW_GAP),
    Head::of("Checks", theme::ROW_GAP),
    Head::of("", theme::NO_GAP),
    Head::of("Order", theme::PAD),
    Head::of("", theme::NO_GAP),
];
const BUILTIN_HEADS: [Head; 4] = [
    Head::of("Repo", theme::RULE_BAR_INDENT),
    Head::of("Review", theme::NO_GAP),
    Head::of("Auto review", theme::NO_GAP),
    Head::of("From", theme::NO_GAP),
];
const EVERYONE_HEADS: [Head; 5] = [
    Head::of("Review", theme::PAD),
    Head::of("Approval", theme::NO_GAP),
    Head::of("Conflicts", theme::NO_GAP),
    Head::of("Checks", theme::NO_GAP),
    Head::of("From", theme::NO_GAP),
];

struct DraftEdit {
    here: bool,
    next: Option<(RuleDraft, bool)>,
    discard: bool,
}

struct RuleTable<'a> {
    lists: &'a RuleLists<'a>,
    group: &'a RuleGroup,
    labels: &'a [RuleNames],
    blank: &'a Blank,
    draft_here: bool,
}

impl RulesSection<'_> {
    pub fn unread(&self, ui: &mut Ui) {
        match &self.state.feed.failed {
            Some(why) => toolparts::red(ui, why),
            None => toolparts::muted(ui, "Reading…"),
        }
    }

    pub fn rules(&mut self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(view) = self.state.feed.answer.clone() else {
            self.unread(ui);
            return;
        };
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
            for (group_at, group) in view.rules.groups.iter().enumerate() {
                Self::band(ui, &group.title, &group.line);
                let draft_here = self
                    .state
                    .new_rule
                    .as_ref()
                    .is_some_and(|draft| draft_group(draft) == group.key);
                self.rule_table(
                    ui,
                    &RuleTable {
                        lists: &lists,
                        group,
                        labels: &labels.rules[group_at],
                        blank: &view.rules.blank,
                        draft_here,
                    },
                    asks,
                );
                if group.key == "repo" && !view.rules.fixed.repos.is_empty() {
                    Self::builtin(ui, &view);
                }
                ui.add_space(theme::SECTION_GAP);
            }
            Self::everyone_table(ui, &view);
            ui.add_space(theme::KIT_SECTION_GAP);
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

    fn head_row(ui: &mut Ui, key: impl egui::AsIdSalt, cols: &[Size], heads: &[Head]) {
        let t = theme::tokens(ui.ctx());
        let row = ui.scope(|ui| {
            TableParts::row_strip(ui, key, TableParts::HEAD_HIGH, cols, None, |strip| {
                for head in heads {
                    strip.cell(|ui| {
                        ui.add_space(head.inset);
                        ui.label(
                            RichText::new(head.words)
                                .font(theme::semibold(theme::SMALL))
                                .color(t.muted),
                        );
                    });
                }
            });
        });
        let rect = row.response.rect;
        Self::rule_line(ui, rect.x_range(), rect.bottom());
    }

    fn rule_line(ui: &Ui, across: egui::Rangef, y: f32) {
        let stroke = egui::Stroke::new(theme::KIT_STROKE, theme::tokens(ui.ctx()).hair);
        ui.painter()
            .hline(across, y - theme::KIT_STROKE / 2.0, stroke);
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

    fn none(ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        ui.label(RichText::new("–").color(t.faint));
    }

    fn everyone_table(ui: &mut Ui, view: &ReposAnswer) {
        let all = &view.rules.fixed.everyone;
        Self::band(ui, "Everyone", "the fallback");
        let cols = [
            Size::exact(theme::RULE_EVERYONE_REVIEW),
            Size::exact(theme::RULE_EVERYONE_SWITCH),
            Size::exact(theme::RULE_EVERYONE_SWITCH),
            Size::exact(theme::RULE_EVERYONE_SWITCH),
            Size::remainder(),
        ];
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = theme::NO_GAP;
            Self::head_row(ui, "everyone-head", &cols, &EVERYONE_HEADS);
            TableParts::row_strip(
                ui,
                "everyone-row",
                TableParts::ROW_HIGH,
                &cols,
                None,
                |strip| {
                    strip.cell(|ui| {
                        ui.add_space(theme::PAD);
                        Self::tone(ui, &all.level);
                    });
                    for s in &all.switches {
                        strip.cell(|ui| {
                            ui.label(&s.value);
                        });
                    }
                    strip.cell(|ui| toolparts::muted(ui, &all.source));
                },
            );
        });
    }

    fn tone(ui: &mut Ui, level: &str) {
        let t = theme::tokens(ui.ctx());
        let colour = match level {
            "Full review" => t.green,
            "Comments only" => t.blue,
            _ => t.muted,
        };
        ui.label(RichText::new(level).color(colour));
    }

    fn builtin(ui: &mut Ui, view: &ReposAnswer) {
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::ROW_GAP);
        toolparts::muted(
            ui,
            "Built in: each repo's Auto review switch is the lowest rule of this group.",
        );
        ui.add_space(theme::ROW_GAP);
        let cols = [
            Size::exact(theme::RULE_BUILTIN_REPO),
            Size::exact(theme::RULE_BUILTIN_REVIEW),
            Size::exact(theme::RULE_BUILTIN_SWITCH),
            Size::remainder(),
        ];
        let lines = &view.rules.fixed.repos;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = theme::NO_GAP;
            Self::head_row(ui, "builtin-head", &cols, &BUILTIN_HEADS);
            for (at, line) in lines.iter().enumerate() {
                let start = at == 0
                    || lines[at - 1].level != line.level
                    || lines[at - 1].source != line.source;
                if start && at > 0 {
                    Self::rule_line(ui, ui.max_rect().x_range(), ui.cursor().top());
                }
                let (switch, from) = line
                    .source
                    .split_once(" · ")
                    .unwrap_or((line.source.as_str(), ""));
                let on = switch.ends_with(" on");
                let bar = if line.level == "Comments only" {
                    t.blue
                } else {
                    t.faint
                };
                TableParts::row_strip(
                    ui,
                    ("builtin-row", at),
                    TableParts::ROW_HIGH,
                    &cols,
                    None,
                    |strip| {
                        strip.cell(|ui| {
                            TableParts::row_bar(ui, bar);
                            ui.add_space(theme::RULE_BAR_INDENT);
                            ui.label(RichText::new(&line.name).font(theme::semibold(theme::BODY)));
                        });
                        strip.cell(|ui| {
                            if start {
                                Self::tone(ui, &line.level);
                            }
                        });
                        strip.cell(|ui| {
                            if start {
                                let colour = if on { t.text } else { t.muted };
                                ui.label(
                                    RichText::new(if on { "on" } else { "off" }).color(colour),
                                );
                            }
                        });
                        strip.cell(|ui| {
                            if start {
                                toolparts::muted(ui, from);
                            }
                        });
                    },
                );
            }
        });
    }

    fn rule_cols(ui: &Ui, blank: &Blank) -> [Size; 9] {
        let mut spacing = ui.spacing().clone();
        spacing.button_padding.x = theme::ROW_GAP;
        let fits = |choices: &mut dyn Iterator<Item = &Choice>| {
            toolparts::pick_width(ui.ctx(), &spacing, choices.map(face_of))
        };
        let widest = fits(&mut blank.switches.iter().flat_map(|switch| &switch.choices));
        let switch = |least: f32| Size::exact(widest.max(least));
        let level = fits(&mut blank.levels.iter());
        [
            Size::exact(theme::RULE_COL_REPO),
            Size::exact(theme::RULE_COL_AUTHOR),
            Size::remainder().at_least(level.max(theme::RULE_COL_REVIEW)),
            switch(theme::RULE_COL_APPROVAL),
            switch(theme::RULE_COL_CONFLICTS),
            switch(theme::RULE_COL_CHECKS),
            Size::exact(theme::RULE_COL_TAG),
            Size::exact(theme::RULE_COL_ORDER),
            Size::exact(theme::RULE_COL_DROP),
        ]
    }

    fn rule_table(&mut self, ui: &mut Ui, table: &RuleTable<'_>, asks: &mut Vec<ToolAsk>) {
        let group_key = group_press_key(&table.group.key);
        if table.group.rows.is_empty() && !table.draft_here {
            toolparts::said(ui, self.state.presses.said(&group_key).filter(|s| !s.ok));
            return;
        }
        let t = theme::tokens(ui.ctx());
        let cols = Self::rule_cols(ui, table.blank);
        let mut edits = RowEdits::default();
        let mut draft_edit = DraftEdit {
            here: table.draft_here,
            next: None,
            discard: false,
        };
        let room = ui.available_width();
        let gap = ui.spacing().item_spacing.x;
        let least = cols.iter().map(|col| col.range().min + gap).sum::<f32>() - gap;
        toolparts::sideways(ui, ("rules", &table.group.key), least, |ui| {
            ui.spacing_mut().item_spacing.y = theme::NO_GAP;
            ui.spacing_mut().button_padding.x = theme::ROW_GAP;
            let key = ("rules-head", &table.group.key);
            Self::head_row(ui, key, &cols, &RULE_HEADS);
            let rows = &table.group.rows;
            let saving = self.state.presses.is_flying(&group_key);
            ui.add_enabled_ui(!saving, |ui| {
                LongList::new(("rules", &table.group.key), "Rules", "rule").show(
                    ui,
                    rows.len(),
                    |at| IdSalt::new(rows[at].n),
                    |ui, at| {
                        let row = &rows[at];
                        TableParts::row_strip(
                            ui,
                            ("rules-row", &table.group.key, row.n),
                            TableParts::ROW_HIGH,
                            &cols,
                            (at % 2 == 1).then_some(t.stripe),
                            |strip| {
                                self.row(
                                    strip,
                                    table.lists,
                                    row,
                                    &table.labels[at],
                                    &group_key,
                                    &mut edits,
                                );
                            },
                        );
                        if !row.error.is_empty() {
                            ui.scope(|ui| {
                                ui.set_max_width(room);
                                toolparts::red(ui, &row.error);
                            });
                        }
                    },
                );
            });
            draft_edit = self.draft_row(ui, table, &cols);
        });
        self.apply_rule_edits(ui, &group_key, edits, draft_edit, asks);
    }

    fn draft_row(&self, ui: &mut Ui, table: &RuleTable<'_>, cols: &[Size]) -> DraftEdit {
        let mut next = None;
        let mut discard = false;
        if table.draft_here {
            if let Some(draft) = self.state.new_rule.clone() {
                let t = theme::tokens(ui.ctx());
                let tint = (table.group.rows.len() % 2 == 1).then_some(t.stripe);
                let saving = self.state.presses.is_flying(NEW_RULE_KEY);
                ui.add_enabled_ui(!saving, |ui| {
                    TableParts::row_strip(
                        ui,
                        ("rules-draft", &table.group.key),
                        TableParts::ROW_HIGH,
                        cols,
                        tint,
                        |strip| {
                            let (updated, dropped) =
                                Self::draft_cells(strip, table.blank, table.lists, draft);
                            if dropped {
                                discard = true;
                            } else {
                                next = Some(updated);
                            }
                        },
                    );
                });
            }
        }
        DraftEdit {
            here: table.draft_here,
            next,
            discard,
        }
    }

    fn row<'a>(
        &mut self,
        r: &mut Strip<'_, '_>,
        lists: &RuleLists,
        row: &'a RuleRow,
        names: &'a RuleNames,
        group_key: &str,
        edits: &mut RowEdits<'a>,
    ) {
        crate::profile_fn!();
        r.cell(|ui| {
            ui.add_space(theme::ROW_GAP);
            if let Some(picked) = Self::repo_cell(ui, lists, &row.repo, &names.repo) {
                edits.word = Some((row, Word::Repo(picked)));
            }
        });
        r.cell(|ui| {
            if let Some(ask) = self.who_cell(ui, lists, row, names, group_key) {
                edits.ask = Some(ask);
            }
        });
        r.cell(|ui| {
            if let Some(level) = Self::face(ui, &row.levels, &names.level) {
                edits.word = Some((row, Word::Level(level)));
            }
        });
        for (switch, [_, name]) in row.switches.iter().zip(&names.switches) {
            r.cell(|ui| {
                if !row.uses(&switch.key) {
                    Self::none(ui);
                } else if let Some(v) = Self::face(ui, &switch.choices, name) {
                    edits.word = Some((row, Word::Switch(switch.key.clone(), v)));
                }
            });
        }
        r.cell(|ui| {
            Self::tag_cell(ui, row);
        });
        r.cell(|ui| {
            Self::order_cell(ui, row, names, &mut edits.moved);
        });
        r.cell(|ui| {
            if widgets::icon_button(ui, Icon::Cross, &names.remove, false).clicked() {
                edits.dropped = Some(row);
            }
        });
    }

    fn repo_cell(ui: &mut Ui, lists: &RuleLists, repo: &str, name: &str) -> Option<String> {
        let t = theme::tokens(ui.ctx());
        let options = lists.repo_options(repo);
        let shown = if repo.is_empty() { "any repo" } else { repo };
        ui.scope(|ui| {
            if repo.is_empty() {
                ui.visuals_mut().override_text_color = Some(t.muted);
            }
            toolparts::pick_fitted(ui, name, shown, shown, &options).map(|p| {
                if p == "any repo" {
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
            ui.add(
                egui::Label::new(RichText::new(name).small().color(t.amber))
                    .sense(egui::Sense::hover()),
            )
            .on_hover_text(&odd.text);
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

    fn draft_cells(
        r: &mut Strip<'_, '_>,
        blank: &Blank,
        lists: &RuleLists,
        mut draft: RuleDraft,
    ) -> ((RuleDraft, bool), bool) {
        let mut pressed = false;
        let mut discard = false;
        r.cell(|ui| {
            let t = theme::tokens(ui.ctx());
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new("New").small().color(t.amber));
            if let Some(repo) = Self::repo_cell(ui, lists, &draft.repo, "Repo of the new rule") {
                draft.repo = repo;
                pressed = true;
            }
        });
        r.cell(|ui| {
            let mut who = draft.who.clone();
            let res = ui.add(
                egui::TextEdit::singleline(&mut who)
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
            if res.changed() {
                draft.who = who;
            }
            if res.lost_focus() {
                pressed = true;
            }
            if let Some(picked) = Self::who_pick(ui, lists, "Pick the author of the new rule") {
                draft.who = picked;
                pressed = true;
            }
        });
        r.cell(|ui| {
            if let Some(level) = Self::blank_face(
                ui,
                &blank.levels,
                &draft.level,
                "How the new rule's PRs are reviewed",
            ) {
                draft.level = level;
                pressed = true;
            }
        });
        for switch in &blank.switches {
            r.cell(|ui| {
                let unused = draft.level == "none"
                    || (switch.key == "auto_approve" && draft.level == "comments");
                if unused {
                    Self::none(ui);
                } else if let Some(value) = Self::blank_face(
                    ui,
                    &switch.choices,
                    draft.switch(&switch.key),
                    &format!("{} of the new rule", switch.label),
                ) {
                    draft.set_switch(&switch.key, value);
                    pressed = true;
                }
            });
        }
        r.cell(|_| {});
        r.cell(|_| {});
        r.cell(|ui| {
            if widgets::icon_button(ui, Icon::Cross, "Discard", false).clicked() {
                discard = true;
            }
        });
        ((draft, pressed), discard)
    }

    fn blank_face(ui: &mut Ui, choices: &[Choice], current: &str, name: &str) -> Option<String> {
        let t = theme::tokens(ui.ctx());
        let selected = choices
            .iter()
            .find(|c| c.v == current)
            .or_else(|| choices.iter().find(|c| c.v.is_empty()))?;
        let fallback = selected.v.is_empty();
        let face = if fallback {
            short_of(&selected.l)
        } else {
            &selected.l
        };
        ui.scope(|ui| {
            if fallback {
                ui.visuals_mut().override_text_color = Some(t.muted);
            }
            toolparts::pick_fitted(ui, name, &selected.l, face, choices)
                .and_then(|words| value_of(choices, &words))
        })
        .inner
    }

    fn apply_rule_edits(
        &mut self,
        ui: &mut Ui,
        group_key: &str,
        edits: RowEdits<'_>,
        draft: DraftEdit,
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
        if draft.discard {
            self.state.new_rule = None;
            self.state.sent_rule = None;
        } else if let Some((next, pressed)) = draft.next {
            if self.state.new_rule.is_some() {
                if pressed && self.state.sent_rule.as_ref() != Some(&next) {
                    self.state.sent_rule = Some(next.clone());
                    asks.push(ToolAsk::Repos {
                        key: NEW_RULE_KEY.into(),
                        act: next.act(None),
                    });
                }
                self.state.new_rule = Some(next);
            }
        }
        if draft.here {
            toolparts::muted(ui, "Pick what it changes");
        }
        toolparts::said(ui, self.state.presses.said(group_key).filter(|s| !s.ok));
        if draft.here {
            toolparts::said(ui, self.state.presses.said(NEW_RULE_KEY).filter(|s| !s.ok));
        }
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
