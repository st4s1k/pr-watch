// The Plan order and the Build order on the Sources card (specs/session-settings.md; the maintainer, 2026-11-06: "I want to
// be able to configure in settings what I want for plan and for build"): a table each, one row a step. A step has a Source,
// a Model (Antigravity steps only) and Move up, Move down and Remove; "Add step" under each table. A press runs `set-order`
// (cmds/setorder.rs). Rows on Order follow these; a source that is used up or off is skipped, never switched off.
use crate::controls::{sized, Controls};
use crate::equals::EqualTable;
use crate::icons::Icon;
use crate::reader::settings::{Settings, Source, JOBS};
use crate::reader::sources::Step;
use crate::run::cmd;
use crate::runners::RUNNERS;
use crate::session::chain::{Chain, ChainSources};
use crate::session::masters::Masters;
use crate::settings::{head_name, model, model_key, models_for, row_name};
use crate::sources::Sources;
use crate::tables::{head_cell, inset, Table, HEAD_HIGH};
use crate::theme::{self, regular, semibold, BODY, CONTROL_HIGH, RED, TEXT, TEXT2, TEXT3};
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{Label, RichText, Ui};
use egui_extras::Column;
use std::ops::Range;

const SOURCES: [&str; 3] = ["API credit", "Antigravity", "Subscription"];
const WORDS: [&str; 3] = ["api", "antigravity", "subscription"];
const LANE_NAMES: [&str; 5] = ["Features", "Bugs", "Tests", "Tools", "Refactor"];
const NOT_LISTED: &str = "agy does not list this model, so it is skipped";
const STEP_WIDE: f32 = 34.0;
const ICON_GAP: f32 = 4.0;
const EXCLUDE_PAD: f32 = 4.0;
const ACTIONS_WIDE: f32 = CONTROL_HIGH * 3.0 + ICON_GAP * 2.0;
const TABLE_GAP: f32 = 10.0;
const FOOT_GAP: f32 = 4.0;
const CHEVRON_WIDE: f32 = 20.0;

/// Column widths shared by the Plan and Build tables so their columns stand on one x
struct Cols {
    source: f32,
    model: f32,
    exclude: f32,
}

/// The editable Plan and Build order tables on the Sources card
pub struct OrdersTable;

impl OrdersTable {
    /// The word a source's name stands for
    fn word_of(name: &str) -> &'static str {
        SOURCES
            .iter()
            .position(|s| *s == name)
            .map_or(WORDS[2], |at| WORDS[at])
    }

    /// The Plan table, the Build table, skip lines, the Excluded table, the Equal levels table and the line under them; a file
    /// that cannot be read shows its reason first, and the tables then hold the defaults, which is what the runners use
    pub fn draw(ui: &mut Ui, b: &mut Board, s: &Settings) {
        if let Some(why) = &s.orders_unread {
            Sources::red_note(ui, why);
        }
        let options = Self::model_options(s);
        let cols = Self::widths(ui, s, &options);
        inset(ui, |ui| {
            ui.spacing_mut().item_spacing = theme::GAP;
            Self::table(ui, b, s, "plan", &cols, &options);
            ui.add_space(TABLE_GAP);
            Self::table(ui, b, s, "build", &cols, &options);
            let skips = Self::skip_lines(s);
            if !skips.is_empty() {
                ui.add_space(FOOT_GAP);
                for line in skips {
                    ui.add(Label::new(RichText::new(line).color(TEXT3)).wrap());
                }
            }
            ui.add_space(TABLE_GAP);
            Self::excluded_table(ui, b, s, &cols);
            ui.add_space(TABLE_GAP);
            EqualTable::draw(ui, b, s);
        });
        ui.add_space(FOOT_GAP);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(FOOT_GAP);
            ui.add(
                Label::new(
                    RichText::new(
                        "Rows on Order follow this. A source that is used up or off is skipped.",
                    )
                    .color(TEXT3),
                )
                .wrap(),
            );
        });
    }

    /// The Model dropdown's options: every non-excluded model agy lists
    fn model_options(s: &Settings) -> Vec<String> {
        s.agy.names_without(s.orders.excluded_of("antigravity"))
    }

    /// The widths of the Source, Model and Exclude columns, one for both tables so their columns stand on one x
    fn widths(ui: &Ui, s: &Settings, models: &[String]) -> Cols {
        let pad = ui.spacing().button_padding.x * 2.0 + CHEVRON_WIDE; // the face's padding and chevron
        let text = |w: &str| Widths::text(ui.ctx(), w, regular(BODY)) + pad;
        let source = SOURCES
            .iter()
            .map(|w| text(w))
            .fold(text("Source"), f32::max);
        let stored = s
            .orders
            .plan
            .iter()
            .chain(&s.orders.build)
            .filter_map(|step| match step {
                Step::Agy(m) => Some(Self::model_face(s, m)),
                _ => None,
            });
        let model = models
            .iter()
            .cloned()
            .chain(stored)
            .map(|n| text(&n))
            .fold(text("Model").max(text("Row's own")), f32::max);
        let exclude = text("Exclude");
        Cols {
            source,
            model,
            exclude,
        }
    }

    /// A step's model face: the name agy shows, else the value as stored (red when the step is skipped)
    fn model_face(s: &Settings, model_id: &str) -> String {
        s.agy.name_of(model_id).unwrap_or(model_id).to_string()
    }

    /// The display label for an excluded model id on `source`
    fn excluded_label(s: &Settings, source: &str, model_id: &str) -> String {
        if source == "antigravity" {
            s.agy.name_of(model_id).unwrap_or(model_id).to_string()
        } else {
            model(s, model_id)
        }
    }

    /// One skip line formatted for an excluded model on `source`
    fn skip_line(
        s: &Settings,
        owner: &str,
        source_name: &str,
        source_key: &str,
        model_id: &str,
    ) -> String {
        format!(
            "{owner}: {source_name} {} is skipped, it is excluded",
            Self::excluded_label(s, source_key, model_id)
        )
    }

    /// Skip lines for excluded Antigravity models still named in Plan or Build
    fn skip_orders(s: &Settings, out: &mut Vec<String>) {
        for (title, steps) in [("Plan", &s.orders.plan), ("Build", &s.orders.build)] {
            for step in steps {
                if let Step::Agy(m) = step {
                    if s.orders.is_excluded("antigravity", m) {
                        Self::push_unique(
                            out,
                            format!("{title}: {} is skipped, it is excluded", step.words(&s.agy)),
                        );
                    }
                }
            }
        }
    }

    /// Skip lines for excluded steps dropped from one row's chain (a runner stage or job); fixed order steps already
    /// named by `skip_orders` are not repeated per row
    fn skip_row(
        s: &Settings,
        owner: &str,
        stage: &str,
        pick: Source,
        row: &crate::session::Settings,
        label: &str,
        out: &mut Vec<String>,
    ) {
        let masters = Masters {
            api: true,
            agy: true,
        };
        let src = ChainSources {
            order: s.orders.of(stage),
            cat: &s.agy,
            excluded: &s.orders.excluded,
            equal: &s.orders.equal,
            company: false,
            keyed: true,
        };
        let claude_id = |source: &str, claude: &str| {
            let alias = if claude.is_empty() { "default" } else { claude };
            if s.orders.is_excluded(source, alias) {
                alias.to_string()
            } else if let Some(f) =
                Chain::claude_alias(claude).filter(|f| s.orders.is_excluded(source, f))
            {
                f.to_string()
            } else {
                let canon = Chain::claude_alias(alias).unwrap_or(alias);
                s.orders
                    .excluded_of(source)
                    .iter()
                    .find(|m| Chain::claude_alias(m).unwrap_or(m.as_str()) == canon)
                    .cloned()
                    .unwrap_or_else(|| alias.to_string())
            }
        };
        for step in Chain::skipped_excluded(&src, pick, masters, row, label) {
            let mapped = Chain::step_level(&step, row, label, &s.orders.equal);
            let line = match &step {
                Step::Api => Self::skip_line(
                    s,
                    owner,
                    "API credit",
                    "api",
                    &claude_id("api", &mapped.model),
                ),
                Step::Subscription => Self::skip_line(
                    s,
                    owner,
                    "Subscription",
                    "subscription",
                    &claude_id("subscription", &mapped.model),
                ),
                Step::Agy(m) if m == &row.model => {
                    Self::skip_line(s, owner, "Antigravity", "antigravity", m)
                }
                Step::Agy(_) => continue,
            };
            Self::push_unique(out, line);
        }
    }

    /// Skip lines for excluded models still named on a job row
    fn skip_jobs(s: &Settings, out: &mut Vec<String>) {
        for (key, name, _) in JOBS {
            let Some(j) = s.jobs.get(key) else { continue };
            let (Ok(source), Ok(m)) = (&j.source, &j.model) else {
                continue;
            };
            let row = crate::session::Settings {
                model: m.clone(),
                effort: j.effort.as_deref().unwrap_or("").to_string(),
                flows: String::new(),
            };
            Self::skip_row(s, name, Chain::stage(key), *source, &row, key, out);
        }
    }

    /// Skip lines for excluded models still named on a runner's Plan or Build stage
    fn skip_runners(s: &Settings, out: &mut Vec<String>) {
        for ((key, _), lane_name) in RUNNERS.iter().zip(LANE_NAMES) {
            let Some(lane) = s.lanes.get(*key) else {
                continue;
            };
            let Ok(source) = &lane.source else { continue };
            for (stage_name, stage) in [("plan", &lane.plan), ("build", &lane.build)] {
                let Ok(m) = &stage.model else { continue };
                let row = crate::session::Settings {
                    model: m.clone(),
                    effort: stage.effort.as_deref().unwrap_or("").to_string(),
                    flows: String::new(),
                };
                let owner = format!("{lane_name} {stage_name}");
                Self::skip_row(s, &owner, stage_name, *source, &row, stage_name, out);
            }
        }
    }

    fn push_unique(out: &mut Vec<String>, line: String) {
        if !out.contains(&line) {
            out.push(line);
        }
    }

    /// One skip line per excluded model still named in Plan, Build, a job, or a runner
    fn skip_lines(s: &Settings) -> Vec<String> {
        let mut lines = vec![];
        Self::skip_orders(s, &mut lines);
        Self::skip_jobs(s, &mut lines);
        Self::skip_runners(s, &mut lines);
        lines
    }

    /// Packs item widths into wrapped lines that fit inside `room` points; each returned range indexes `widths`
    fn wrap_ranges(widths: &[f32], gap: f32, room: f32) -> Vec<Range<usize>> {
        let mut lines = vec![];
        let mut start = 0;
        let mut used = 0.0_f32;
        for (i, &w) in widths.iter().enumerate() {
            let need = if used == 0.0 { w } else { used + gap + w };
            if used > 0.0 && need > room {
                lines.push(start..i);
                start = i;
                used = w;
            } else {
                used = need;
            }
        }
        lines.push(start..widths.len());
        lines
    }

    /// Draws the excluded models and Exclude dropdown belonging to `range` on one horizontal line
    #[allow(clippy::too_many_arguments)]
    fn draw_excluded_line(
        ui: &mut Ui,
        b: &mut Board,
        s: &Settings,
        word: &str,
        excluded: &[String],
        choices: &[String],
        cols: &Cols,
        range: Range<usize>,
    ) {
        ui.spacing_mut().item_spacing.x = ICON_GAP;
        for idx in range {
            if let Some(m) = excluded.get(idx) {
                let label = Self::excluded_label(s, word, m);
                ui.label(RichText::new(&label).color(TEXT));
                Controls::quiet(
                    ui,
                    b,
                    Icon::Close,
                    &format!("Remove {label}"),
                    word,
                    true,
                    cmd(&["set-order", "exclude", word, "remove", m]),
                );
            } else {
                let name = format!("Exclude {word}");
                let picked = ui
                    .add_enabled_ui(!choices.is_empty(), |ui| {
                        sized(ui, cols.exclude, |ui| {
                            Controls::dropdown(ui, &name, "Exclude", choices, &[])
                        })
                    })
                    .inner;
                if let Some(o) = picked {
                    let value = if word == "antigravity" {
                        s.agy.value_of(&o).unwrap_or(&o).to_string()
                    } else {
                        model_key(s, &o)
                    };
                    b.press(
                        format!("{name}: {o}"),
                        cmd(&["set-order", "exclude", word, "add", &value]),
                    );
                }
            }
        }
    }

    /// The Excluded models table: one row per source, wrapping excluded models and the Exclude dropdown to stay inside the card
    fn excluded_table(ui: &mut Ui, b: &mut Board, s: &Settings, cols: &Cols) {
        let models_wide = (ui.available_width() - cols.source - theme::GAP.x).max(cols.exclude);
        let ctx = ui.ctx().clone();
        Table::striped(ui, "excluded")
            .column(Column::exact(cols.source))
            .column(Column::remainder().clip(true))
            .header(HEAD_HIGH, |mut h| {
                h.col(|ui| {
                    head_cell(ui);
                    ui.label(RichText::new("Excluded").font(semibold(BODY)).color(TEXT2));
                });
                h.col(|ui| head_name(ui, "Models", false));
            })
            .body(|mut body| {
                for (source_name, word) in SOURCES.iter().zip(WORDS) {
                    let excluded = s.orders.excluded_of(word);
                    let choices = if word == "antigravity" {
                        s.agy.names_without(excluded)
                    } else {
                        models_for(s, word)
                    };
                    let mut widths: Vec<f32> = excluded
                        .iter()
                        .map(|m| {
                            Widths::text(&ctx, &Self::excluded_label(s, word, m), regular(BODY))
                                + ICON_GAP
                                + CONTROL_HIGH
                                + EXCLUDE_PAD
                        })
                        .collect();
                    widths.push(cols.exclude);
                    let lines = Self::wrap_ranges(&widths, ICON_GAP, models_wide);
                    let row_high = lines.len() as f32 * CONTROL_HIGH
                        + (lines.len().saturating_sub(1) as f32) * theme::GAP.y;
                    body.row(row_high, |mut row| {
                        row.col(|ui| {
                            ui.label(row_name(source_name));
                        });
                        row.col(|ui| {
                            if lines.len() == 1 {
                                Self::draw_excluded_line(
                                    ui,
                                    b,
                                    s,
                                    word,
                                    excluded,
                                    &choices,
                                    cols,
                                    lines[0].clone(),
                                );
                            } else {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = theme::GAP.y;
                                    for range in &lines {
                                        ui.horizontal(|ui| {
                                            Self::draw_excluded_line(
                                                ui,
                                                b,
                                                s,
                                                word,
                                                excluded,
                                                &choices,
                                                cols,
                                                range.clone(),
                                            );
                                        });
                                    }
                                });
                            }
                        });
                    });
                }
            });
    }

    fn table(
        ui: &mut Ui,
        b: &mut Board,
        s: &Settings,
        stage: &str,
        cols: &Cols,
        models: &[String],
    ) {
        let title = if stage == "plan" { "Plan" } else { "Build" };
        let steps = s.orders.of(stage);
        let id = |what: &str, i: usize| format!("{title} step {} {what}", i + 1);
        Table::striped(ui, ("order", stage))
            .column(Column::exact(STEP_WIDE))
            .column(Column::exact(cols.source))
            .column(Column::exact(cols.model))
            .column(Column::exact(ACTIONS_WIDE))
            .column(Column::remainder().clip(true))
            .header(HEAD_HIGH, |mut h| {
                h.col(|ui| {
                    head_cell(ui);
                    ui.label(RichText::new(title).font(semibold(BODY)).color(TEXT2));
                });
                for (i, n) in ["Source", "Model", "", ""].into_iter().enumerate() {
                    h.col(|ui| head_name(ui, n, i < 2));
                }
            })
            .body(|mut body| {
                for (i, step) in steps.iter().enumerate() {
                    let n = (i + 1).to_string();
                    body.row(CONTROL_HIGH, |mut row| {
                        row.col(|ui| {
                            ui.label(RichText::new(&n).color(TEXT3));
                        });
                        row.col(|ui| {
                            let read = SOURCES
                                [WORDS.iter().position(|w| *w == step.source()).unwrap_or(2)];
                            let name = id("source", i);
                            if let Some(o) = sized(ui, cols.source, |ui| {
                                Controls::dropdown(ui, &name, read, &SOURCES, &[])
                            }) {
                                b.press(
                                    format!("{name}: {o}"),
                                    cmd(&["set-order", stage, "source", &n, Self::word_of(&o)]),
                                );
                            }
                        });
                        row.col(|ui| match step {
                            Step::Agy(model) => {
                                let face = Self::model_face(s, model);
                                let red = !step.listed(&s.agy);
                                let name = id("model", i);
                                let shown = ui.scope(|ui| {
                                    if red {
                                        ui.visuals_mut().override_text_color = Some(RED);
                                    }
                                    sized(ui, cols.model, |ui| {
                                        Controls::dropdown(ui, &name, &face, models, &[])
                                    })
                                });
                                let picked = shown.inner;
                                if red {
                                    shown.response.on_hover_text(NOT_LISTED);
                                }
                                if let Some(o) = picked {
                                    let value = s.agy.value_of(&o).unwrap_or(&o);
                                    b.press(
                                        format!("{name}: {o}"),
                                        cmd(&["set-order", stage, "model", &n, value]),
                                    );
                                }
                            }
                            _ => {
                                ui.add_space(ui.spacing().button_padding.x);
                                ui.label(RichText::new("Row's own").color(TEXT3));
                            }
                        });
                        row.col(|ui| {
                            ui.spacing_mut().item_spacing.x = ICON_GAP;
                            let o = format!("{title} {n}");
                            let first = (i == 0).then_some("It is the first step.");
                            let last = (i + 1 == steps.len()).then_some("It is the last step.");
                            Controls::quiet_why(
                                ui,
                                b,
                                Icon::Up,
                                "Move up",
                                &o,
                                first,
                                cmd(&["set-order", stage, "up", &n]),
                            );
                            Controls::quiet_why(
                                ui,
                                b,
                                Icon::Down,
                                "Move down",
                                &o,
                                last,
                                cmd(&["set-order", stage, "down", &n]),
                            );
                            Controls::quiet(
                                ui,
                                b,
                                Icon::Close,
                                "Remove step",
                                &o,
                                true,
                                cmd(&["set-order", stage, "remove", &n]),
                            );
                        });
                        row.col(|_| {}); // the filler: every step runs in its place, the ones after Subscription too
                    });
                }
                body.row(CONTROL_HIGH, |mut row| {
                    row.col(|_| {});
                    row.col(|ui| {
                        let name = format!("{title} add step");
                        if let Some(o) = sized(ui, cols.source, |ui| {
                            Controls::dropdown(ui, &name, "Add step", &SOURCES, &[])
                        }) {
                            b.press(
                                format!("{name}: {o}"),
                                cmd(&["set-order", stage, "add", Self::word_of(&o)]),
                            );
                        }
                    });
                    row.col(|_| {});
                    row.col(|_| {});
                    row.col(|_| {});
                });
            });
    }
}
