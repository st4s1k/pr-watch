// Runners' Settings, as one table (round 3: the same component for the same job), adaptive (the maintainer, 2026-10-30:
// "one row if it fits, two rows if doesnt"): a card wide enough for it has one row for each runner, named by its lane,
// then its plan model and effort, build model and effort, source (dropdowns, one of several) and workflows (a
// switch); a narrower one, as the top's left column (quiz "Two columns"), two rows, a model over its effort. Then the
// API credit, the cloud and Antigravity, as a grid of facts (sources.rs). Words as the terminal board's SessionSettings.tsx.
use crate::controls::{face_width, flip, pick};
use crate::read::text;
use crate::run::cmd;
use crate::runners::RUNNERS;
use crate::sources::{self, paint_line, source_line, source_pick, top, LINE_HIGH};
use crate::tables::{head_cell, inset, HEAD_HIGH};
use crate::theme::{regular, BODY, CONTROL_HIGH, TEXT, TEXT3};
use crate::Board;
use eframe::egui::{self, pos2, vec2, Align, Align2, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use serde_json::Value;

/// Each runner's row named by the lane it builds, in RUNNERS' order
const LANES: [&str; 5] = ["Features", "Bugs", "Tests", "Tools", "Rust"];

/// The table's inset on each side (tables.rs `inset`), taken off the card's width before the row is measured
const INSET: f32 = 6.0;

pub fn settings(ui: &mut Ui, b: &mut Board) {
    let r = b.read.clone();
    // adaptive: one row for a runner when the card is as wide as that row needs (measured from the faces of the
    // dropdowns as last drawn, not a fixed width), else two as before
    let one = one_row_width(ui).is_some_and(|need| need + INSET <= ui.available_width());
    let room = ui.available_width();
    egui::ScrollArea::horizontal()
        .id_salt(("settings scroll", one))
        .show(ui, |ui| {
            ui.set_max_width(room); // the last column takes what is left of the card, not of an endless scroll
            inset(ui, |ui| {
                if one {
                    one_row(ui, b, &r);
                } else {
                    two_rows(ui, b, &r);
                }
            })
        });
    sources::foot(ui, b, &r);
}

/// The widths the one-row layout needs, side by side: each column as wide as its widest cell (a dropdown's face as it
/// was last drawn, a name or a header measured), the gaps between them. None until every dropdown has been drawn once
fn one_row_width(ui: &Ui) -> Option<f32> {
    let gap = ui.spacing().item_spacing.x;
    let words = |w: &str| {
        ui.painter()
            .layout_no_wrap(w.to_string(), regular(BODY), TEXT)
            .size()
            .x
    };
    let widest = |what: &dyn Fn(&str) -> String, head: &str| -> Option<f32> {
        RUNNERS.iter().try_fold(words(head), |most, (key, _)| {
            Some(most.max(face_width(ui.ctx(), &what(owner(key)))?))
        })
    };
    let columns = [
        LANES.iter().fold(words("Runner"), |m, l| m.max(words(l))),
        widest(&|o| format!("{o} plan model"), "Plan model")?,
        widest(&|o| format!("{o} plan effort"), "Plan effort")?,
        widest(&|o| format!("{o} build model"), "Build model")?,
        widest(&|o| format!("{o} build effort"), "Build effort")?,
        widest(&|o| format!("source {o}"), "Source")?,
        words("Workflows").max(SWITCH_WIDE),
    ];
    Some(columns.iter().sum::<f32>() + gap * (columns.len() - 1) as f32)
}

/// A switch's width (controls.rs `switch`)
const SWITCH_WIDE: f32 = 28.0;

/// A dropdown of a runner's plan or build: `what` is "model" or "effort"
fn plan_pick(ui: &mut Ui, b: &mut Board, r: &Value, key: &str, part: &str, what: &str) {
    let s = &r["settings"][key];
    let id = format!("{} {part} {what}", owner(key));
    let run = |value: &str| cmd(&["set-setting", owner(key), &format!("{part}.{what}"), value]);
    if what == "model" {
        let shown = model(r, text(&s[part], "model"));
        pick(ui, b, &id, &shown, &models(r), &[], |label| run(&model_key(r, label)));
    } else {
        let shown = effort(text(&s[part], "effort"));
        pick(ui, b, &id, &shown, &EFFORTS.map(effort), &[], |label| run(&effort_value(label)));
    }
}

/// A runner's workflows switch
fn workflows_switch(ui: &mut Ui, b: &mut Board, r: &Value, key: &str) {
    let on = r["settings"][key]["workflows"].as_bool() == Some(true);
    let name = format!("workflows {}", owner(key));
    flip(ui, b, &name, on, |on| {
        cmd(&["set-setting", owner(key), "workflows", if on { "true" } else { "false" }])
    });
}

/// One row for each runner, when the card is wide enough: its name, then plan model, plan effort, build model, build
/// effort, source and workflows, each in a column of its own
fn one_row(ui: &mut Ui, b: &mut Board, r: &Value) {
    TableBuilder::new(ui)
        .id_salt(("settings", true))
        .vscroll(false)
        .striped(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .columns(Column::auto(), 6)
        .column(Column::remainder().clip(true))
        .header(HEAD_HIGH, |mut h| {
            for name in [
                "Runner",
                "Plan model",
                "Plan effort",
                "Build model",
                "Build effort",
                "Source",
                "Workflows",
            ] {
                h.col(|ui| {
                    head_cell(ui);
                    ui.label(RichText::new(name).color(TEXT3));
                });
            }
        })
        .body(|mut body| {
            for ((key, _), lane) in RUNNERS.iter().zip(LANES) {
                let line = source_line(r, key);
                let tall = line.is_some();
                body.row(CONTROL_HIGH + if tall { LINE_HIGH } else { 0.0 }, |mut row| {
                    row.col(|ui| {
                        top(ui, tall, CONTROL_HIGH, |ui| {
                            ui.label(RichText::new(lane).color(TEXT));
                        })
                    });
                    for (part, what) in [
                        ("plan", "model"),
                        ("plan", "effort"),
                        ("build", "model"),
                        ("build", "effort"),
                    ] {
                        row.col(|ui| top(ui, tall, CONTROL_HIGH, |ui| plan_pick(ui, b, r, key, part, what)));
                    }
                    row.col(|ui| {
                        if let Some(line) = &line {
                            let at = ui.max_rect().left_top() + vec2(0.0, CONTROL_HIGH + 1.0);
                            paint_line(ui, line, at, Align2::LEFT_TOP);
                        }
                        top(ui, tall, CONTROL_HIGH, |ui| source_pick(ui, b, r, key))
                    });
                    row.col(|ui| top(ui, tall, CONTROL_HIGH, |ui| workflows_switch(ui, b, r, key)));
                });
            }
        });
}

/// Two rows for each runner when the card is narrow: a model over its effort, the source over the switch
fn two_rows(ui: &mut Ui, b: &mut Board, r: &Value) {
    TableBuilder::new(ui)
        .id_salt(("settings", false))
        .vscroll(false)
        .striped(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::auto().at_least(60.0))
        .column(Column::auto())
        .column(Column::auto())
        .column(Column::remainder().clip(true))
        .header(HEAD_HIGH, |mut h| {
            for name in ["Runner", "Plan", "Build", "Source, workflows"] {
                h.col(|ui| {
                    head_cell(ui);
                    ui.label(RichText::new(name).color(TEXT3));
                });
            }
        })
        .body(|mut body| {
            for ((key, _), lane) in RUNNERS.iter().zip(LANES) {
                let line = source_line(r, key);
                let tall = line.is_some();
                // two controls and the air around them
                let high = 2.0 * CONTROL_HIGH + 8.0;
                body.row(high + if tall { LINE_HIGH } else { 0.0 }, |mut row| {
                    row.col(|ui| {
                        top(ui, tall, high, |ui| {
                            ui.label(RichText::new(lane).color(TEXT));
                        })
                    });
                    for part in ["plan", "build"] {
                        row.col(|ui| {
                            top(ui, tall, high, |ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    plan_pick(ui, b, r, key, part, "model");
                                    plan_pick(ui, b, r, key, part, "effort");
                                });
                            })
                        });
                    }
                    // the source over the workflows' switch, as a model over its effort
                    row.col(|ui| {
                        // the line's end is the column's: it sits under the runner's controls, as far left as it needs
                        if let Some(line) = &line {
                            let cell = ui.max_rect();
                            let at = pos2(cell.right() - 6.0, cell.top() + high);
                            paint_line(ui, line, at, Align2::RIGHT_TOP);
                        }
                        top(ui, tall, high, |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                source_pick(ui, b, r, key);
                                ui.horizontal(|ui| {
                                    workflows_switch(ui, b, r, key);
                                    ui.label(RichText::new("Workflows").color(TEXT3));
                                });
                            });
                        })
                    });
                });
            }
        });
}

/// The model the dropdown's words name: its key in the read (the words show its version)
fn model_key(r: &Value, label: &str) -> String {
    r["model_versions"]
        .as_object()
        .and_then(|m| m.keys().find(|k| model(r, k) == label))
        .cloned()
        .unwrap_or_else(|| label.to_string())
}

/// The effort the dropdown's words name
fn effort_value(label: &str) -> String {
    match label {
        "By size" => "by-size".into(),
        other => other.to_string(),
    }
}

/// A runner's name in a press: its key, "runner" for the queue runner's
pub(crate) fn owner(key: &str) -> &str {
    if key.is_empty() {
        "runner"
    } else {
        key
    }
}

const EFFORTS: [&str; 7] = [
    "by-size", "default", "low", "medium", "high", "xhigh", "max",
];

fn model(r: &Value, key: &str) -> String {
    let v = text(&r["model_versions"][key], "version");
    if v.is_empty() {
        key.to_string()
    } else {
        v.to_string()
    }
}

fn models(r: &Value) -> Vec<String> {
    r["model_versions"]
        .as_object()
        .map(|m| m.keys().map(|k| model(r, k)).collect())
        .unwrap_or_default()
}

/// An effort as the dropdown shows it, on its face and in its list
fn effort(e: &str) -> String {
    match e {
        "by-size" => "By size".to_string(),
        "" => "default".to_string(),
        e => e.to_string(),
    }
}
