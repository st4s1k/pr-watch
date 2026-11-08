// Runners' Settings, as one table (round 3: the same component for the same job), adaptive (the maintainer, 2026-10-30:
// "one row if it fits, two rows if doesnt"): a card wide enough for it has one row for each runner, named by its lane,
// then its plan model and effort, build model and effort, source (dropdowns, one of several) and workflows (a
// switch); a narrower one, as the top's left column (quiz "Two columns"), two rows, a model over its effort. A row's
// name (a runner's lane) is semibold in the text colour, as a table's row header (the maintainer, 2026-10-30: "the
// first column values need to stand out somehow"). Under the table, after a gap, By size: the effort each item size
// takes, in a small table of its own: a Plan row and a Build row, the sizes centred across the top. Then the API credit
// and Antigravity, as a grid of facts (sources.rs). Words as the terminal board's SessionSettings.tsx. What is drawn is the typed Settings the reader made
// (reader/settings.rs): a value it does not know is shown red as it is stored, the reason on hover, never as a default.
use crate::controls::{face_width, flip, pick};
use crate::read::settings as settings_of;
use crate::reader::settings::{job, BySize, JobSet, Known, LaneSet, Settings, JOBS, JOB_EFFORTS, SIZE_EFFORTS};
use crate::run::{cmd, Cmd};
use crate::runners::RUNNERS;
use crate::sources::{self, source_pick};
use crate::tables::{head_cell, inset, HEAD_HIGH};
use crate::theme::{regular, semibold, BODY, CONTROL_HIGH, RED, TEXT, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{self, Align, FontId, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};

/// Each runner's row named by the lane it builds, in RUNNERS' order
const LANES: [&str; 5] = ["Features", "Bugs", "Tests", "Tools", "Refactor"];

/// The table's inset on each side (tables.rs `inset`), taken off the card's width before the row is measured
const INSET: f32 = 6.0;

pub fn settings(ui: &mut Ui, b: &mut Board) {
    let set = settings_of(&b.read);
    // adaptive: one row for a runner when the card is as wide as that row needs (measured from the faces of the
    // dropdowns as last drawn, not a fixed width), else two as before
    let need = one_row_width(ui);
    let room = ui.available_width();
    let one = need.is_some_and(|need| need + INSET <= room);
    let why = two_rows_why(need, room);
    egui::ScrollArea::horizontal()
        .id_salt(("settings scroll", one))
        .show(ui, |ui| {
            ui.set_max_width(room); // the last column takes what is left of the card, not of an endless scroll
            inset(ui, |ui| {
                if one {
                    one_row(ui, b, &set);
                } else {
                    two_rows(ui, b, &set);
                }
                by_size(ui, b, &set);
                if let Some(why) = why {
                    ui.label(RichText::new(why).color(TEXT3)); // why the card shows two lines a runner
                }
            })
        });
    sources::foot(ui, b, &set);
}

/// The foot line that says why a runner takes two lines: what one line needs and what the card has; none when one fits
pub fn two_rows_why(need: Option<f32>, room: f32) -> Option<String> {
    let need = need.filter(|need| need + INSET > room)?;
    Some(format!("Two lines a runner. One line needs {:.0} pt, this card has {room:.0}. Drag the border to Usage.", need + INSET))
}

/// The widths the one-row layout needs, side by side: each column as wide as its widest cell (a dropdown's face as it
/// was last drawn, a name or a header measured), the gaps between them. None until every dropdown has been drawn once
fn one_row_width(ui: &Ui) -> Option<f32> {
    let gap = ui.spacing().item_spacing.x;
    let words = |w: &str| text_width(ui, w, regular(BODY));
    // a column's name over faces starts as far in as their value (head_name)
    let pad = ui.spacing().button_padding.x;
    let widest = |what: &dyn Fn(&str) -> String, head: &str| -> Option<f32> {
        RUNNERS.iter().try_fold(words(head) + pad, |most, (key, _)| {
            Some(most.max(face_width(ui.ctx(), &what(owner(key)))?))
        })
    };
    let columns = [
        LANES
            .iter()
            .copied()
            .chain(JOBS.iter().map(|(_, n, _)| *n))
            .fold(words("Runner"), |m, l| m.max(text_width(ui, l, semibold(BODY)))),
        widest(&|o| format!("{o} plan model"), "Plan model")?,
        widest(&|o| format!("{o} plan effort"), "Plan effort")?,
        widest(&|o| format!("{o} build model"), "Build model")?,
        widest(&|o| format!("{o} build effort"), "Build effort")?,
        widest(&|o| format!("source {o}"), "Source")?,
        words("Workflows").max(SWITCH_WIDE),
    ];
    Some(columns.iter().sum::<f32>() + gap * (columns.len() - 1) as f32)
}

/// How wide `words` are in `font`
fn text_width(ui: &Ui, words: &str, font: FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(words.to_string(), font, TEXT)
        .size()
        .x
}

/// A row's name, as a table's row header: semibold in the text colour, so the first column stands out from the values
/// after it. A runner's lane, and a size's name in By size's table of rows
fn row_name(name: &str) -> RichText {
    RichText::new(name).font(semibold(BODY)).color(TEXT)
}

/// A switch's width (controls.rs `switch`)
const SWITCH_WIDE: f32 = 28.0;

/// A dropdown whose stored value is not known: that value on its face in red, why on hover. A pick replaces it
pub(crate) fn red_pick<S: AsRef<str>>(ui: &mut Ui, b: &mut Board, id: &str, why: &str, options: &[S], run: impl Fn(&str) -> Cmd) {
    if b.picks.contains_key(id) {
        return pick(ui, b, id, "", options, &[], None, run); // picked now: the face shows the pick
    }
    ui.scope(|ui| {
        ui.visuals_mut().override_text_color = Some(RED);
        pick(ui, b, id, bad_value(why), options, &[], Some(why), run);
    });
}

/// The value a red line quotes ("state/sessions.json: tools build model \"bad model\" is not a model name" → bad model);
/// "?" when it quotes none
fn bad_value(why: &str) -> &str {
    match (why.find('"'), why.rfind('"')) {
        (Some(first), Some(last)) if first < last => &why[first + 1..last],
        _ => "?",
    }
}

/// A runner's settings; the runner's own defaults when the read has none for its key
fn lane_of<'a>(s: &'a Settings, key: &str) -> std::borrow::Cow<'a, LaneSet> {
    s.lanes.get(key).map_or_else(|| std::borrow::Cow::Owned(LaneSet::default()), std::borrow::Cow::Borrowed)
}

/// A background job's settings; its fallback when the read has none for its key
fn job_of<'a>(s: &'a Settings, key: &str) -> std::borrow::Cow<'a, JobSet> {
    s.jobs
        .get(key)
        .map_or_else(|| std::borrow::Cow::Owned(job(&serde_json::Map::new(), key)), std::borrow::Cow::Borrowed)
}

/// A dropdown of a background job's model or effort (no By size)
fn job_pick(ui: &mut Ui, b: &mut Board, s: &Settings, key: &str, what: &str) {
    let j = job_of(s, key);
    let id = format!("{key} {what}");
    let run = |value: &str| cmd(&["set-setting", key, what, value]);
    if what == "model" {
        match &j.model {
            Ok(alias) => pick(ui, b, &id, &model(s, alias), &models(s), &[], None, |label| run(&model_key(s, label))),
            Err(why) => red_pick(ui, b, &id, why, &models(s), |label| run(&model_key(s, label))),
        }
    } else {
        match &j.effort {
            Ok(e) => pick(ui, b, &id, &effort(e), &JOB_EFFORTS, &[], None, run),
            Err(why) => red_pick(ui, b, &id, why, &JOB_EFFORTS, run),
        }
    }
}

/// A dropdown of a runner's plan or build: `what` is "model" or "effort"
fn plan_pick(ui: &mut Ui, b: &mut Board, s: &Settings, key: &str, part: &str, what: &str) {
    let lane = lane_of(s, key);
    let stage = if part == "plan" { &lane.plan } else { &lane.build };
    let id = format!("{} {part} {what}", owner(key));
    let run = |value: &str| cmd(&["set-setting", owner(key), &format!("{part}.{what}"), value]);
    if what == "model" {
        match &stage.model {
            Ok(alias) => pick(ui, b, &id, &model(s, alias), &models(s), &[], None, |label| run(&model_key(s, label))),
            Err(why) => red_pick(ui, b, &id, why, &models(s), |label| run(&model_key(s, label))),
        }
    } else {
        match &stage.effort {
            Ok(e) => {
                let shown = effort(e);
                let by_size = b.picks.get(&id).unwrap_or(&shown) == "By size";
                let hover = by_size.then(|| by_size_hover(s, part));
                pick(ui, b, &id, &shown, &EFFORTS.map(effort), &[], hover.as_deref(), |label| run(&effort_value(label)));
            }
            Err(why) => red_pick(ui, b, &id, why, &EFFORTS.map(effort), |label| run(&effort_value(label))),
        }
    }
}

/// A column's name in the names row. Over dropdowns it starts as far in as the value on their faces: a flat face has no
/// edge for the name to line up with
fn head_name(ui: &mut Ui, name: &str, over_faces: bool) {
    head_cell(ui);
    if over_faces {
        ui.add_space(ui.spacing().button_padding.x);
    }
    ui.label(RichText::new(name).color(TEXT3));
}

/// The item sizes, across the By size table
const SIZES: [&str; 4] = ["S", "M", "L", "XL"];

/// What the heading cell says on hover
const BY_SIZE_HEADING: &str =
    "The effort a plan or build session takes when its runner's effort is By size, for each item size.";

/// The air, over the table's own spacing, between the runners' table and By size: By size is a part of its own, not the
/// table's last row
const BY_SIZE_GAP: f32 = 10.0;

/// By size, under the runners' table (the maintainer, 2026-10-30, on its first look, one row under the table: "looks
/// like it's part of the table above, and also looks like By size S together"): after a gap a small table of its own,
/// "By size" in its top-left cell, the sizes centred across the top, and two rows, Plan and Build, each size a dropdown
fn by_size(ui: &mut Ui, b: &mut Board, s: &Settings) {
    ui.add_space(BY_SIZE_GAP);
    TableBuilder::new(ui)
        .id_salt(("by size", "across"))
        .vscroll(false)
        .striped(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .columns(Column::auto(), 1 + SIZES.len())
        .header(HEAD_HIGH, |mut h| {
            h.col(|ui| {
                head_cell(ui);
                ui.label(RichText::new("By size").font(semibold(BODY)).color(TEXT2))
                    .on_hover_text(BY_SIZE_HEADING);
            });
            for size in SIZES {
                h.col(|ui| head_centred(ui, size));
            }
        })
        .body(|mut body| {
            for (stage, name) in [("plan", "Plan"), ("build", "Build")] {
                body.row(CONTROL_HIGH, |mut row| {
                    row.col(|ui| {
                        ui.label(row_name(name));
                    });
                    for size in SIZES {
                        row.col(|ui| size_pick(ui, b, stage, size, s.by_size.row(stage).get(size)));
                    }
                });
            }
        });
}

/// A column's name in the middle of its column (not centred_and_justified: it would grow an auto column)
fn head_centred(ui: &mut Ui, name: &str) {
    head_cell(ui);
    ui.add_space(((ui.available_width() - text_width(ui, name, regular(BODY))) / 2.0).max(0.0));
    ui.label(RichText::new(name).color(TEXT3));
}

/// The dropdown of the effort a size takes in a stage's row (`got` is what the reader made of it: red when it is not
/// an effort)
fn size_pick(ui: &mut Ui, b: &mut Board, stage: &str, size: &str, got: Option<&Known>) {
    let id = format!("by size {stage} {}", size.to_lowercase());
    let run = |value: &str| cmd(&["set-setting", "by-size", stage, size, value]);
    match got.cloned().unwrap_or_else(|| Ok(default_effort(stage, size))) {
        Ok(effort) => pick(ui, b, &id, &effort, &SIZE_EFFORTS, &[], None, run),
        Err(why) => red_pick(ui, b, &id, &why, &SIZE_EFFORTS, run),
    }
}

/// What a size takes in a stage's row till one is set
fn default_effort(stage: &str, size: &str) -> String {
    BySize::default().row(stage).get(size).and_then(|k| k.clone().ok()).unwrap_or_default()
}

/// The effort a size takes in a stage's row as read (the reader checks it); its default when it is not a good one: the
/// red face says so
fn size_effort(s: &Settings, stage: &str, size: &str) -> String {
    s.by_size.row(stage).get(size).and_then(|k| k.clone().ok()).unwrap_or_else(|| default_effort(stage, size))
}

/// What a face that reads "By size" says on hover: the saved effort of each size in the stage's row, sizes with the same
/// effort together
fn by_size_hover(s: &Settings, stage: &str) -> String {
    let mut groups: Vec<(String, Vec<&str>)> = vec![];
    for size in SIZES {
        let effort = size_effort(s, stage, size);
        match groups.iter_mut().find(|(e, _)| *e == effort) {
            Some((_, sizes)) => sizes.push(size),
            None => groups.push((effort, vec![size])),
        }
    }
    if groups.len() == 1 {
        return format!("By size: {} effort for every item size. Set it under the table.", groups[0].0);
    }
    let list = |sizes: &[&str]| match sizes.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => sizes[0].to_string(),
    };
    let said: Vec<String> = groups
        .iter()
        .enumerate()
        .map(|(i, (effort, sizes))| match (i, sizes.len()) {
            (0, 1) => format!("{effort} effort for an {} item", sizes[0]),
            (0, _) => format!("{effort} effort for {} items", list(sizes)),
            _ => format!("{effort} for {}", list(sizes)),
        })
        .collect();
    format!("By size: {}. Set it under the table.", said.join(", "))
}

/// A runner's workflows switch
fn workflows_switch(ui: &mut Ui, b: &mut Board, s: &Settings, key: &str) {
    let on = lane_of(s, key).workflows;
    let name = format!("workflows {}", owner(key));
    flip(ui, b, &name, on, |on| {
        cmd(&["set-setting", owner(key), "workflows", if on { "true" } else { "false" }])
    });
}

/// One row for each runner, when the card is wide enough: its name, then plan model, plan effort, build model, build
/// effort, source and workflows, each in a column of its own
fn one_row(ui: &mut Ui, b: &mut Board, s: &Settings) {
    TableBuilder::new(ui)
        .id_salt(("settings", true))
        .vscroll(false)
        .striped(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .columns(Column::auto(), 6)
        .column(Column::remainder().clip(true))
        .header(HEAD_HIGH, |mut h| {
            for (i, name) in [
                "Runner",
                "Plan model",
                "Plan effort",
                "Build model",
                "Build effort",
                "Source",
                "Workflows",
            ]
            .into_iter()
            .enumerate()
            {
                h.col(|ui| head_name(ui, name, (1..=5).contains(&i)));
            }
        })
        .body(|mut body| {
            for ((key, _), lane) in RUNNERS.iter().zip(LANES) {
                body.row(CONTROL_HIGH, |mut row| {
                    row.col(|ui| {
                        ui.label(row_name(lane));
                    });
                    for (part, what) in [
                        ("plan", "model"),
                        ("plan", "effort"),
                        ("build", "model"),
                        ("build", "effort"),
                    ] {
                        row.col(|ui| plan_pick(ui, b, s, key, part, what));
                    }
                    row.col(|ui| source_pick(ui, b, s, key));
                    row.col(|ui| {
                        // the switch under the middle of its column's name (the column only runs on to the card's edge
                        // so its stripe does; the name says where it is)
                        ui.add_space((text_width(ui, "Workflows", regular(BODY)) - SWITCH_WIDE) / 2.0);
                        workflows_switch(ui, b, s, key)
                    });
                });
            }
            for (key, name, _) in JOBS {
                body.row(CONTROL_HIGH, |mut row| {
                    row.col(|ui| {
                        ui.label(row_name(name));
                    });
                    for what in ["model", "effort"] {
                        row.col(|ui| job_pick(ui, b, s, key, what));
                    }
                    row.col(|_| {});
                    row.col(|_| {});
                    row.col(|ui| source_pick(ui, b, s, key));
                    row.col(|_| {});
                });
            }
        });
}

/// Two rows for each runner when the card is narrow: a model over its effort, the source over the switch
fn two_rows(ui: &mut Ui, b: &mut Board, s: &Settings) {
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
            for (i, name) in ["Runner", "Plan", "Build", "Source, workflows"].into_iter().enumerate() {
                h.col(|ui| head_name(ui, name, i > 0));
            }
        })
        .body(|mut body| {
            for ((key, _), lane) in RUNNERS.iter().zip(LANES) {
                // two controls and the air around them
                body.row(2.0 * CONTROL_HIGH + 8.0, |mut row| {
                    row.col(|ui| {
                        ui.label(row_name(lane));
                    });
                    for part in ["plan", "build"] {
                        row.col(|ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                plan_pick(ui, b, s, key, part, "model");
                                plan_pick(ui, b, s, key, part, "effort");
                            });
                        });
                    }
                    // the source over the workflows' switch, as a model over its effort
                    row.col(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            source_pick(ui, b, s, key);
                            ui.horizontal(|ui| {
                                workflows_switch(ui, b, s, key);
                                ui.label(RichText::new("Workflows").color(TEXT3));
                            });
                        });
                    });
                });
            }
            for (key, name, _) in JOBS {
                body.row(2.0 * CONTROL_HIGH + 8.0, |mut row| {
                    row.col(|ui| {
                        ui.label(row_name(name));
                    });
                    row.col(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            job_pick(ui, b, s, key, "model");
                            job_pick(ui, b, s, key, "effort");
                        });
                    });
                    row.col(|_| {});
                    row.col(|ui| {
                        source_pick(ui, b, s, key);
                    });
                });
            }
        });
}

/// The model the dropdown's words name: its alias (the words show its version)
fn model_key(s: &Settings, label: &str) -> String {
    s.models.iter().find(|m| m.version == label).map_or_else(|| label.to_string(), |m| m.alias.clone())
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

/// A model alias as the dropdown shows it: its version, else the alias
fn model(s: &Settings, key: &str) -> String {
    s.models.iter().find(|m| m.alias == key).map_or_else(|| key.to_string(), |m| m.version.clone())
}

fn models(s: &Settings) -> Vec<String> {
    s.models.iter().map(|m| m.version.clone()).collect()
}

/// An effort as the dropdown shows it, on its face and in its list
fn effort(e: &str) -> String {
    match e {
        "by-size" => "By size".to_string(),
        "" => "default".to_string(),
        e => e.to_string(),
    }
}
