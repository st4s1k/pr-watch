// Runners' Settings, as one table (round 3: the same component for the same job), adaptive (the maintainer, 2026-10-30:
// "one row if it fits, two rows if doesnt"): a card wide enough for it has one row for each runner, named by its lane,
// then its plan model and effort, build model and effort, source (dropdowns, one of several) and workflows (a
// switch); a narrower one, as the top's left column (quiz "Two columns"), two rows, a model over its effort. A row's
// name (a runner's lane) is semibold in the text colour, as a table's row header (the maintainer, 2026-10-30: "the
// first column values need to stand out somehow"). Every dropdown face of a column is one width, each column its own,
// the text at the left and the chevron at the right edge (the maintainer, 2026-11-07: "chevrons should be all aligned
// in settings"). Under the table, after a gap, By size: the effort each item size takes, in a small table of its own, a
// Plan row and a Build row, its sizes under the runners' columns. The API credit and Antigravity switches are the Sources
// card's (sources.rs). The four jobs have a Settings part of their own under the Jobs table (jobset.rs). Words as the
// terminal board's SessionSettings.tsx. What is drawn is the typed Settings the reader made (reader/settings.rs): a
// value it does not know is shown red as it is stored, the reason on hover, never as a default.
use crate::controls::{sized, widest_face, Barred, Controls};
use crate::read::settings as settings_of;
use crate::reader::settings::{
    review_model, BySize, Known, LaneSet, Settings, Source, SIZE_EFFORTS,
};
use crate::run::{cmd, Cmd};
use crate::runners::RUNNERS;
use crate::sources::Sources;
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
    // dropdowns by their words, not a fixed width), else two as before
    let need = one_row_width(ui);
    let room = ui.available_width();
    let one = need.is_some_and(|need| need + INSET <= room);
    let why = two_rows_why(need, room);
    egui::ScrollArea::horizontal()
        .id_salt(("settings scroll", one))
        .show(ui, |ui| {
            ui.set_max_width(room); // the last column takes what is left of the card, not of an endless scroll
            inset(ui, |ui| {
                let w = wide(ui);
                if one {
                    one_row(ui, b, &set, w.as_ref());
                } else {
                    two_rows(ui, b, &set, w.as_ref());
                }
                by_size(ui, b, &set, w.as_ref(), one);
                if let Some(why) = why {
                    ui.label(RichText::new(why).color(TEXT3)); // why the card shows two lines a runner
                }
            })
        });
}

/// The foot line that says why a runner takes two lines: what one line needs and what the card has; none when one fits
pub fn two_rows_why(need: Option<f32>, room: f32) -> Option<String> {
    let need = need.filter(|need| need + INSET > room)?;
    Some(format!("Two lines a runner. One line needs {:.0} pt, this card has {room:.0}. Drag the border to Usage.", need + INSET))
}

/// The widths the one-row layout needs, side by side: each column as wide as its widest cell (a dropdown's face by its
/// words, a name or a header measured), the gaps between them. None until every dropdown has been drawn once
fn one_row_width(ui: &Ui) -> Option<f32> {
    let w = wide(ui)?;
    Some(one_cols(ui, &w).iter().sum::<f32>() + ui.spacing().item_spacing.x * 6.0)
}

/// How wide each column's faces are: the words and chevron of its widest, as drawn once
struct Wide {
    runner: f32,
    plan_model: f32,
    plan_effort: f32,
    build_model: f32,
    build_effort: f32,
    source: f32,
}

/// The widest natural face of each column, None until every dropdown has been drawn once. Natural, never the widened
/// width (controls.rs `face`): a widened face would measure its own widening. By size's faces S, M, L and XL stand under
/// Plan model, Plan effort, Build model and Build effort, so they count in those columns
fn wide(ui: &Ui) -> Option<Wide> {
    let ctx = ui.ctx();
    let widest = |names: Vec<String>| widest_face(ctx, names);
    let runners =
        |f: &dyn Fn(&str) -> String| RUNNERS.iter().map(|(k, _)| f(owner(k))).collect::<Vec<_>>();
    let size = |i: usize| {
        let mut names = ["plan", "build"]
            .map(|st| format!("by size {st} {}", SIZES[i].to_lowercase()))
            .to_vec();
        if i > 0 {
            names.extend(
                ["model", "effort"]
                    .map(|what| format!("by size review {} {what}", SIZES[i].to_lowercase())),
            ); // the Review row's faces (S has none)
        }
        widest(names)
    };
    let runner = LANES
        .iter()
        .fold(text_width(ui, "Runner", regular(BODY)), |m, n| {
            m.max(text_width(ui, n, semibold(BODY)))
        });
    Some(Wide {
        runner,
        plan_model: widest(runners(&|o| format!("{o} plan model")))?.max(size(0)?),
        plan_effort: widest(runners(&|o| format!("{o} plan effort")))?.max(size(1)?),
        build_model: widest(runners(&|o| format!("{o} build model")))?.max(size(2)?),
        build_effort: widest(runners(&|o| format!("{o} build effort")))?.max(size(3)?),
        source: widest(runners(&|o| format!("source {o}")))?,
    })
}

/// A column: its faces' width, or its name (which starts as far in as the faces' words), whichever is wider
fn col(ui: &Ui, faces: f32, head: &str) -> f32 {
    faces.max(text_width(ui, head, regular(BODY)) + ui.spacing().button_padding.x)
}

/// The one-row view's seven columns: Runner, Plan model, Plan effort, Build model, Build effort, Source, Workflows
fn one_cols(ui: &Ui, w: &Wide) -> [f32; 7] {
    [
        w.runner,
        col(ui, w.plan_model, "Plan model"),
        col(ui, w.plan_effort, "Plan effort"),
        col(ui, w.build_model, "Build model"),
        col(ui, w.build_effort, "Build effort"),
        col(ui, w.source, "Source"),
        col(ui, SWITCH_WIDE, "Workflows"),
    ]
}

/// A stage's column in the two-row view: its model over its effort, both as wide as the wider
fn stack(w: &Wide, plan: bool) -> f32 {
    if plan {
        w.plan_model.max(w.plan_effort)
    } else {
        w.build_model.max(w.build_effort)
    }
}

/// The two-row view's columns: Runner, Plan, Build; the Source column takes the rest
fn two_cols(ui: &Ui, w: &Wide) -> [f32; 3] {
    [
        w.runner,
        col(ui, stack(w, true), "Plan, model and effort"),
        col(ui, stack(w, false), "Build, model and effort"),
    ]
}

/// The width to draw a column's faces at: the measured one, or none yet (the first frames draw each face at its own)
fn or_none(w: Option<&Wide>, f: impl Fn(&Wide) -> f32) -> f32 {
    w.map_or(0.0, f)
}

/// How wide `words` are in `font`
pub(crate) fn text_width(ui: &Ui, words: &str, font: FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(words.to_string(), font, TEXT)
        .size()
        .x
}

/// A row's name, as a table's row header: semibold in the text colour, so the first column stands out from the values
/// after it. A runner's lane, and a size's name in By size's table of rows
pub(crate) fn row_name(name: &str) -> RichText {
    RichText::new(name).font(semibold(BODY)).color(TEXT)
}

/// A switch's width (controls.rs `switch`)
const SWITCH_WIDE: f32 = 28.0;

/// A dropdown whose stored value is not known: that value on its face in red, why on hover. A pick replaces it
pub(crate) fn red_pick<S: AsRef<str>>(
    ui: &mut Ui,
    b: &mut Board,
    id: &str,
    why: &str,
    options: &[S],
    run: impl Fn(&str) -> Cmd,
) {
    if b.picks.contains_key(id) {
        return Controls::pick(ui, b, id, "", options, &[], None, run); // picked now: the face shows the pick
    }
    ui.scope(|ui| {
        ui.visuals_mut().override_text_color = Some(RED);
        Controls::pick(ui, b, id, bad_value(why), options, &[], Some(why), run);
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
    s.lanes.get(key).map_or_else(
        || std::borrow::Cow::Owned(LaneSet::default()),
        std::borrow::Cow::Borrowed,
    )
}

/// A dropdown of a runner's plan or build: `what` is "model" or "effort"
fn plan_pick(ui: &mut Ui, b: &mut Board, s: &Settings, key: &str, part: &str, what: &str) {
    let lane = lane_of(s, key);
    let stage = if part == "plan" {
        &lane.plan
    } else {
        &lane.build
    };
    let id = format!("{} {part} {what}", owner(key));
    let run = |value: &str| cmd(&["set-setting", owner(key), &format!("{part}.{what}"), value]);
    if what == "model" {
        let list = models_for_source(s, lane.source.as_ref().ok());
        match &stage.model {
            Ok(alias) => Controls::pick(ui, b, &id, &model(s, alias), &list, &[], None, |label| {
                run(&model_key(s, label))
            }),
            Err(why) => red_pick(ui, b, &id, why, &list, |label| run(&model_key(s, label))),
        }
    } else {
        match &stage.effort {
            Ok(e) => {
                let shown = effort(e);
                let by_size = b.picks.get(&id).unwrap_or(&shown) == "By size";
                let hover = by_size.then(|| by_size_hover(s, part));
                Controls::pick(
                    ui,
                    b,
                    &id,
                    &shown,
                    &EFFORTS.map(effort),
                    &[],
                    hover.as_deref(),
                    |label| run(&effort_value(label)),
                );
            }
            Err(why) => red_pick(ui, b, &id, why, &EFFORTS.map(effort), |label| {
                run(&effort_value(label))
            }),
        }
    }
}

/// A column's name in the names row. Over dropdowns it starts as far in as the value on their faces: a flat face has no
/// edge for the name to line up with
pub(crate) fn head_name(ui: &mut Ui, name: &str, over_faces: bool) {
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
    "The effort a plan or build session takes when its runner's effort is By size, for each item size. The Review row holds the model and the effort of the review after an M, L or XL build.";

/// The air, over the table's own spacing, between the runners' table and By size: By size is a part of its own, not the
/// table's last row
const BY_SIZE_GAP: f32 = 10.0;

/// By size, under the runners' table (the maintainer, 2026-10-30, on its first look, one row under the table: "looks
/// like it's part of the table above, and also looks like By size S together"): after a gap a small table of its own,
/// "By size" in its top-left cell, its sizes across the top, and two rows, Plan and Build, each size a dropdown. It lines
/// up with the runners' table above it: its first column is the Runner column, and S, M, L and XL stand where the columns
/// after it stand, each face the width of the face above (one-row view: Plan model, Plan effort, Build model, Build
/// effort; two-row view: Plan, Build, Source, then its own). Heads at the left over the text; the last column runs on to
/// the card's edge so its stripes do
fn by_size(ui: &mut Ui, b: &mut Board, s: &Settings, w: Option<&Wide>, one: bool) {
    ui.add_space(BY_SIZE_GAP);
    let (first, cols, faces) = match w {
        None => (60.0, [60.0; 3], [0.0; 4]),
        Some(w) if one => {
            let c = one_cols(ui, w);
            (
                c[0],
                [c[1], c[2], c[3]],
                [w.plan_model, w.plan_effort, w.build_model, w.build_effort],
            )
        }
        Some(w) => {
            let c = two_cols(ui, w);
            (
                c[0],
                [c[1], c[2], col(ui, w.source, "Source")],
                [stack(w, true), stack(w, false), w.source, w.build_effort],
            )
        }
    };
    TableBuilder::new(ui)
        .id_salt(("by size", "across"))
        .vscroll(false)
        .striped(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::exact(first))
        .column(Column::exact(cols[0]))
        .column(Column::exact(cols[1]))
        .column(Column::exact(cols[2]))
        .column(Column::remainder().clip(true))
        .header(HEAD_HIGH, |mut h| {
            h.col(|ui| {
                head_cell(ui);
                ui.label(RichText::new("By size").font(semibold(BODY)).color(TEXT2))
                    .on_hover_text(BY_SIZE_HEADING);
            });
            for size in SIZES {
                h.col(|ui| head_name(ui, size, true));
            }
        })
        .body(|mut body| {
            for (stage, name) in [("plan", "Plan"), ("build", "Build")] {
                body.row(CONTROL_HIGH, |mut row| {
                    row.col(|ui| {
                        ui.label(row_name(name));
                    });
                    for (i, size) in SIZES.into_iter().enumerate() {
                        row.col(|ui| {
                            sized(ui, faces[i], |ui| {
                                size_pick(ui, b, stage, size, s.by_size.row(stage).get(size))
                            })
                        });
                    }
                });
            }
            // the Review row: a model over an effort for M, L and XL; an S item has no review
            body.row(2.0 * CONTROL_HIGH + 8.0, |mut row| {
                row.col(|ui| {
                    ui.label(row_name("Review"));
                });
                for (i, size) in SIZES.into_iter().enumerate() {
                    row.col(|ui| review_cell(ui, b, s, size, faces[i]));
                }
            });
        });
}

/// One size's cell of the Review row: its model over its effort, or "no review" for a size that has none
fn review_cell(ui: &mut Ui, b: &mut Board, s: &Settings, size: &str, wide: f32) {
    let Some(cell) = s.by_size.review.get(size) else {
        ui.add_space(ui.spacing().button_padding.x); // as far in as the faces' words
        ui.label(RichText::new("no review").color(TEXT3))
            .on_hover_text("An S item has no review: its tests, written first, are its check.");
        return;
    };
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        sized(ui, wide, |ui| {
            review_pick(ui, b, s, size, "model", &cell.model);
            review_pick(ui, b, s, size, "effort", &cell.effort);
        });
    });
}

/// The model or effort dropdown of a size's review (`got`: red when the reader does not know it). Sonnet and Haiku are greyed
/// in the model list: "never for a review"
fn review_pick(ui: &mut Ui, b: &mut Board, s: &Settings, size: &str, what: &str, got: &Known) {
    let id = format!("by size review {} {what}", size.to_lowercase());
    let set = |value: &str| cmd(&["set-setting", "by-size", "review", size, what, value]);
    if what == "effort" {
        match got {
            Ok(e) => Controls::pick(ui, b, &id, e, &SIZE_EFFORTS, &[], None, set),
            Err(why) => red_pick(ui, b, &id, why, &SIZE_EFFORTS, set),
        }
        return;
    }
    let (list, never) = (
        models(s),
        s.models
            .iter()
            .filter(|m| !review_model(&m.alias))
            .map(|m| m.version.clone())
            .collect::<Vec<_>>(),
    );
    match got {
        Ok(alias) => Controls::pick_barred(
            ui,
            b,
            &id,
            &model(s, alias),
            &list,
            &[],
            None,
            &Barred {
                options: &never,
                note: "never for a review",
            },
            |label| set(&model_key(s, label)),
        ),
        Err(why) => red_pick(ui, b, &id, why, &list, |label| set(&model_key(s, label))),
    }
}

/// The dropdown of the effort a size takes in a stage's row (`got` is what the reader made of it: red when it is not
/// an effort)
fn size_pick(ui: &mut Ui, b: &mut Board, stage: &str, size: &str, got: Option<&Known>) {
    let id = format!("by size {stage} {}", size.to_lowercase());
    let run = |value: &str| cmd(&["set-setting", "by-size", stage, size, value]);
    match got
        .cloned()
        .unwrap_or_else(|| Ok(default_effort(stage, size)))
    {
        Ok(effort) => Controls::pick(ui, b, &id, &effort, &SIZE_EFFORTS, &[], None, run),
        Err(why) => red_pick(ui, b, &id, &why, &SIZE_EFFORTS, run),
    }
}

/// What a size takes in a stage's row till one is set
fn default_effort(stage: &str, size: &str) -> String {
    BySize::default()
        .row(stage)
        .get(size)
        .and_then(|k| k.clone().ok())
        .unwrap_or_default()
}

/// The effort a size takes in a stage's row as read (the reader checks it); its default when it is not a good one: the
/// red face says so
fn size_effort(s: &Settings, stage: &str, size: &str) -> String {
    s.by_size
        .row(stage)
        .get(size)
        .and_then(|k| k.clone().ok())
        .unwrap_or_else(|| default_effort(stage, size))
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
        return format!(
            "By size: {} effort for every item size. Set it under the table.",
            groups[0].0
        );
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
    Controls::flip(ui, b, &name, on, |on| {
        cmd(&[
            "set-setting",
            owner(key),
            "workflows",
            if on { "true" } else { "false" },
        ])
    });
}

/// One row for each runner, when the card is wide enough: its name, then plan model, plan effort, build model, build
/// effort, source and workflows, each in a column of its own
fn one_row(ui: &mut Ui, b: &mut Board, s: &Settings, w: Option<&Wide>) {
    let cols = w.map_or([60.0; 7], |w| one_cols(ui, w));
    let mut t = TableBuilder::new(ui)
        .id_salt(("settings", true))
        .vscroll(false)
        .striped(true)
        .cell_layout(Layout::left_to_right(Align::Center));
    for c in &cols[..6] {
        t = t.column(Column::exact(*c));
    }
    t.column(Column::remainder().clip(true))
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
                h.col(|ui| head_name(ui, name, i > 0));
            }
        })
        .body(|mut body| {
            for ((key, _), lane) in RUNNERS.iter().zip(LANES) {
                body.row(CONTROL_HIGH, |mut row| {
                    row.col(|ui| {
                        ui.label(row_name(lane));
                    });
                    for (part, what, wide) in [
                        ("plan", "model", or_none(w, |w| w.plan_model)),
                        ("plan", "effort", or_none(w, |w| w.plan_effort)),
                        ("build", "model", or_none(w, |w| w.build_model)),
                        ("build", "effort", or_none(w, |w| w.build_effort)),
                    ] {
                        row.col(|ui| sized(ui, wide, |ui| plan_pick(ui, b, s, key, part, what)));
                    }
                    row.col(|ui| {
                        sized(ui, or_none(w, |w| w.source), |ui| {
                            Sources::pick(ui, b, s, key)
                        })
                    });
                    row.col(|ui| {
                        // the switch starts where its column's name starts, as far in as the faces' words
                        ui.add_space(ui.spacing().button_padding.x);
                        workflows_switch(ui, b, s, key)
                    });
                });
            }
        });
}

/// Two rows for each runner when the card is narrow: a model over its effort, the source over the switch
fn two_rows(ui: &mut Ui, b: &mut Board, s: &Settings, w: Option<&Wide>) {
    let [runner, plan, build] = w.map_or([60.0; 3], |w| two_cols(ui, w));
    TableBuilder::new(ui)
        .id_salt(("settings", false))
        .vscroll(false)
        .striped(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::exact(runner))
        .column(Column::exact(plan))
        .column(Column::exact(build))
        .column(Column::remainder().clip(true))
        .header(HEAD_HIGH, |mut h| {
            for (i, name) in [
                "Runner",
                "Plan, model and effort",
                "Build, model and effort",
                "Source, workflows",
            ]
            .into_iter()
            .enumerate()
            {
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
                                sized(ui, or_none(w, |w| stack(w, part == "plan")), |ui| {
                                    plan_pick(ui, b, s, key, part, "model");
                                    plan_pick(ui, b, s, key, part, "effort");
                                });
                            });
                        });
                    }
                    // the source over the workflows' switch, as a model over its effort
                    row.col(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            sized(ui, or_none(w, |w| w.source), |ui| {
                                Sources::pick(ui, b, s, key)
                            });
                            ui.horizontal(|ui| {
                                // the switch starts where the Source text starts; its word is in the text colour
                                ui.add_space(ui.spacing().button_padding.x);
                                workflows_switch(ui, b, s, key);
                                ui.label(RichText::new("Workflows").color(TEXT));
                            });
                        });
                    });
                });
            }
        });
}

/// The model the dropdown's words name: its alias (the words show its version)
pub(crate) fn model_key(s: &Settings, label: &str) -> String {
    s.models
        .iter()
        .find(|m| m.version == label)
        .map_or_else(|| label.to_string(), |m| m.alias.clone())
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
pub(crate) fn model(s: &Settings, key: &str) -> String {
    s.models
        .iter()
        .find(|m| m.alias == key)
        .map_or_else(|| key.to_string(), |m| m.version.clone())
}

pub(crate) fn models(s: &Settings) -> Vec<String> {
    s.models.iter().map(|m| m.version.clone()).collect()
}

/// Claude model labels for `source`, omitting any excluded on that source
pub(crate) fn models_for(s: &Settings, source: &str) -> Vec<String> {
    s.models
        .iter()
        .filter(|m| !s.orders.is_excluded(source, &m.alias))
        .map(|m| m.version.clone())
        .collect()
}

/// Claude model labels for a runner's `source`, omitting models excluded on that source
fn models_for_source(s: &Settings, source: Option<&Source>) -> Vec<String> {
    match source {
        Some(Source::Api) => models_for(s, "api"),
        Some(Source::Subscription) => models_for(s, "subscription"),
        _ => models(s),
    }
}

/// An effort as the dropdown shows it, on its face and in its list
pub(crate) fn effort(e: &str) -> String {
    match e {
        "by-size" => "By size".to_string(),
        "" => "default".to_string(),
        e => e.to_string(),
    }
}
