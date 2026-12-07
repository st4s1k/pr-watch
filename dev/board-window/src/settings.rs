use crate::controls::{sized, widest_face, Barred, Controls};
use crate::read::settings as settings_of;
use crate::reader::settings::{
    review_model, Known, LaneSet, RunsWhere, Settings, BY_SIZE, SIZE_EFFORTS,
};
use crate::reader::sources::Step;
use crate::run::{cmd, Cmd};
use crate::runners::RUNNERS;
use crate::session::chain::Chain;
use crate::sources::Sources;
use crate::tables::{head_cell, inset, HEAD_HIGH};
use crate::Board;
use eframe::egui::{self, FontId, RichText, Ui};
use egui_extras::Column;
use prw_ui::tables::TableParts;
use prw_ui::theme::{self, regular, semibold, BODY, CONTROL_HIGH};

const INSET: f32 = 6.0;

pub fn settings(ui: &mut Ui, b: &mut Board) {
    let set = settings_of(&b.read);
    let need = one_row_width(ui);
    let room = ui.available_width();
    let one = need.is_some_and(|need| need + INSET <= room);
    let why = two_rows_why(need, room);
    egui::ScrollArea::horizontal()
        .id_salt(("settings scroll", one))
        .show(ui, |ui| {
            ui.set_max_width(room);
            inset(ui, |ui| {
                let w = wide(ui);
                if one {
                    one_row(ui, b, &set, w.as_ref());
                } else {
                    two_rows(ui, b, &set, w.as_ref());
                }
                by_size(ui, b, &set, w.as_ref(), one);
                if let Some(why) = why {
                    let t = theme::tokens(ui.ctx());
                    ui.label(RichText::new(why).color(t.faint));
                }
            });
        });
}

pub fn two_rows_why(need: Option<f32>, room: f32) -> Option<String> {
    let need = need.filter(|need| need + INSET > room)?;
    Some(format!("Two lines a runner. One line needs {:.0} pt, this card has {room:.0}. Drag the border to Usage.", need + INSET))
}

fn one_row_width(ui: &Ui) -> Option<f32> {
    let w = wide(ui)?;
    Some(one_cols(ui, &w).iter().sum::<f32>() + ui.spacing().item_spacing.x * 7.0)
}

struct Wide {
    runner: f32,
    plan_model: f32,
    plan_effort: f32,
    build_model: f32,
    build_effort: f32,
    source: f32,
    runs_on: f32,
}

fn wide(ui: &Ui) -> Option<Wide> {
    let ctx = ui.ctx();
    let widest = |names: Vec<String>| widest_face(ctx, names);
    let runners =
        |f: &dyn Fn(&str) -> String| RUNNERS.iter().map(|(k, _)| f(owner(k))).collect::<Vec<_>>();
    let size = |i: usize| {
        let names = ["plan", "build", "review"]
            .iter()
            .filter(|st| i > 0 || **st != "review")
            .flat_map(|st| {
                ["model", "effort"]
                    .map(|what| format!("by size {st} {} {what}", SIZES[i].to_lowercase()))
            })
            .collect();
        widest(names)
    };
    let runner = RUNNERS
        .iter()
        .fold(text_width(ui, "Runner", regular(BODY)), |m, (_, n)| {
            m.max(text_width(ui, n, semibold(BODY)))
        });
    Some(Wide {
        runner,
        plan_model: widest(runners(&|o| format!("{o} plan model")))?.max(size(0)?),
        plan_effort: widest(runners(&|o| format!("{o} plan effort")))?.max(size(1)?),
        build_model: widest(runners(&|o| format!("{o} build model")))?.max(size(2)?),
        build_effort: widest(runners(&|o| format!("{o} build effort")))?.max(size(3)?),
        source: widest(runners(&|o| format!("source {o}")))?,
        runs_on: widest(runners(&|o| format!("runs on {o}")))?,
    })
}

fn col(ui: &Ui, faces: f32, head: &str) -> f32 {
    faces.max(text_width(ui, head, regular(BODY)) + ui.spacing().button_padding.x)
}

fn one_cols(ui: &Ui, w: &Wide) -> [f32; 8] {
    [
        w.runner,
        col(ui, w.plan_model, "Plan model"),
        col(ui, w.plan_effort, "Plan effort"),
        col(ui, w.build_model, "Build model"),
        col(ui, w.build_effort, "Build effort"),
        col(ui, w.source, "Source"),
        col(ui, w.runs_on, "Runs on"),
        col(ui, SWITCH_WIDE, "Workflows"),
    ]
}

fn stack(w: &Wide, plan: bool) -> f32 {
    if plan {
        w.plan_model.max(w.plan_effort)
    } else {
        w.build_model.max(w.build_effort)
    }
}

fn two_cols(ui: &Ui, w: &Wide) -> [f32; 3] {
    [
        w.runner,
        col(ui, stack(w, true), "Plan, model and effort"),
        col(ui, stack(w, false), "Build, model and effort"),
    ]
}

fn or_none(w: Option<&Wide>, f: impl Fn(&Wide) -> f32) -> f32 {
    w.map_or(0.0, f)
}

pub(crate) fn text_width(ui: &Ui, words: &str, font: FontId) -> f32 {
    let t = theme::tokens(ui.ctx());
    ui.painter()
        .layout_no_wrap(words.to_string(), font, t.text)
        .size()
        .x
}

pub(crate) fn row_name(ui: &Ui, name: &str) -> RichText {
    let t = theme::tokens(ui.ctx());
    RichText::new(name).font(semibold(BODY)).color(t.text)
}

const SWITCH_WIDE: f32 = 28.0;

pub(crate) fn red_pick<S: AsRef<str>>(
    ui: &mut Ui,
    b: &mut Board,
    id: &str,
    why: &str,
    options: &[S],
    run: impl Fn(&str) -> Cmd,
) {
    let t = theme::tokens(ui.ctx());
    if b.picks.contains_key(id) {
        return Controls::pick(ui, b, id, "", options, None, run);
    }
    ui.scope(|ui| {
        ui.visuals_mut().override_text_color = Some(t.red);
        Controls::pick(ui, b, id, bad_value(why), options, Some(why), run);
    });
}

fn bad_value(why: &str) -> &str {
    match (why.find('"'), why.rfind('"')) {
        (Some(first), Some(last)) if first < last => &why[first + 1..last],
        _ => "?",
    }
}

fn lane_of<'a>(s: &'a Settings, key: &str) -> std::borrow::Cow<'a, LaneSet> {
    s.lanes.get(key).map_or_else(
        || std::borrow::Cow::Owned(LaneSet::default()),
        std::borrow::Cow::Borrowed,
    )
}

fn plan_pick(ui: &mut Ui, b: &mut Board, s: &Settings, key: &str, part: &str, what: &str) {
    let lane = lane_of(s, key);
    let stage = if part == "plan" {
        &lane.plan
    } else {
        &lane.build
    };
    let id = format!("{} {part} {what}", owner(key));
    let run = |value: &str| cmd(&["set-setting", owner(key), &format!("{part}.{what}"), value]);
    let got = if what == "model" {
        &stage.model
    } else {
        &stage.effort
    };
    let hover = matches!(got, Ok(v) if b.picks.get(&id).map_or(v == BY_SIZE, |p| p == "By size"))
        .then(|| by_size_hover(s, part));
    if what == "model" {
        let mut list = models(s);
        list.insert(0, effort(BY_SIZE));
        match got {
            Ok(alias) => Controls::pick(
                ui,
                b,
                &id,
                &model(s, alias),
                &list,
                hover.as_deref(),
                |label| run(&model_key(s, label)),
            ),
            Err(why) => red_pick(ui, b, &id, why, &list, |label| run(&model_key(s, label))),
        }
    } else {
        match got {
            Ok(e) => Controls::pick(
                ui,
                b,
                &id,
                &effort(e),
                &EFFORTS.map(effort),
                hover.as_deref(),
                |label| run(&effort_value(label)),
            ),
            Err(why) => red_pick(ui, b, &id, why, &EFFORTS.map(effort), |label| {
                run(&effort_value(label))
            }),
        }
    }
}

pub(crate) fn head_name(ui: &mut Ui, name: &str, over_faces: bool) {
    let t = theme::tokens(ui.ctx());
    head_cell(ui);
    if over_faces {
        ui.add_space(ui.spacing().button_padding.x);
    }
    ui.label(RichText::new(name).color(t.faint));
}

const SIZES: [&str; 4] = ["S", "M", "L", "XL"];

const BY_SIZE_HEADING: &str =
    "The model and effort a plan or build session takes when its runner's model or effort is By size, for each item size. The Review row holds the review after an M, L or XL build.";

const BY_SIZE_GAP: f32 = 10.0;

pub const BY_SIZE_SOURCE: &str = "by size source";

pub(crate) fn picked_source(b: &Board, s: &Settings, id: &str) -> Step {
    b.picks
        .get(id)
        .and_then(|label| Step::ALL.into_iter().find(|step| step.label() == label))
        .unwrap_or_else(|| Sources::in_use(s))
}

pub(crate) fn source_pick(
    ui: &mut Ui,
    b: &mut Board,
    s: &Settings,
    id: &str,
    prefix: &str,
    step: Step,
) -> bool {
    ui.horizontal(|ui| {
        let t = theme::tokens(ui.ctx());
        ui.label(RichText::new("Source").color(t.muted));
        let labels = Step::ALL.map(|step| step.label());
        let notes: Vec<String> = Step::ALL
            .iter()
            .map(|step| Sources::note_of(s, *step).unwrap_or_default())
            .collect();
        let face = match Sources::note_of(s, step) {
            Some(note) => format!("{} \u{b7} {note}", step.label()),
            None => step.label().to_string(),
        };
        if let Some(label) = Controls::dropdown_face(ui, id, step.label(), &face, &labels, &notes) {
            if !prefix.is_empty() {
                b.picks.retain(|key, _| !key.starts_with(prefix));
            }
            b.picks.insert(id.into(), label);
            return true;
        }
        false
    })
    .inner
}

fn by_size(ui: &mut Ui, b: &mut Board, s: &Settings, w: Option<&Wide>, one: bool) {
    ui.add_space(BY_SIZE_GAP);
    let step = picked_source(b, s, BY_SIZE_SOURCE);
    source_pick(ui, b, s, BY_SIZE_SOURCE, "by size ", step);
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
    TableParts::striped(ui, ("by size", "across"))
        .column(Column::exact(first))
        .column(Column::exact(cols[0]))
        .column(Column::exact(cols[1]))
        .column(Column::exact(cols[2]))
        .column(Column::remainder().clip(true))
        .header(HEAD_HIGH, |mut h| {
            h.col(|ui| {
                let t = theme::tokens(ui.ctx());
                head_cell(ui);
                ui.label(RichText::new("By size").font(semibold(BODY)).color(t.muted))
                    .on_hover_text(BY_SIZE_HEADING);
            });
            for size in SIZES {
                h.col(|ui| head_name(ui, size, true));
            }
        })
        .body(|mut body| {
            for (stage, name) in [("plan", "Plan"), ("build", "Build"), ("review", "Review")] {
                body.row(2.0 * CONTROL_HIGH + 8.0, |mut row| {
                    row.col(|ui| {
                        ui.label(row_name(ui, name));
                    });
                    for (i, size) in SIZES.into_iter().enumerate() {
                        row.col(|ui| cell_picks(ui, b, s, step, stage, size, faces[i]));
                    }
                });
            }
        });
}

fn cell_picks(
    ui: &mut Ui,
    b: &mut Board,
    s: &Settings,
    step: Step,
    stage: &str,
    size: &str,
    wide: f32,
) {
    let Some(cell) = s.by_size.stage(step.word(), stage, size) else {
        let t = theme::tokens(ui.ctx());
        ui.add_space(ui.spacing().button_padding.x);
        ui.label(RichText::new("no review").color(t.faint))
            .on_hover_text("An S item has no review: its tests, written first, are its check.");
        return;
    };
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        sized(ui, wide, |ui| {
            cell_pick(ui, b, s, (step, stage, size), "model", &cell.model);
            cell_pick(ui, b, s, (step, stage, size), "effort", &cell.effort);
        });
    });
}

pub(crate) fn source_models(s: &Settings, step: Step) -> Vec<(String, String)> {
    match step {
        Step::Agy(pool, _) => s
            .agy
            .of_pool(pool)
            .filter(|m| Chain::offers(&step, &m.value, &s.agy))
            .map(|m| (m.name.clone(), m.value.clone()))
            .collect(),
        _ => s
            .models
            .iter()
            .map(|m| (m.version.clone(), m.alias.clone()))
            .collect(),
    }
}

fn cell_pick(
    ui: &mut Ui,
    b: &mut Board,
    s: &Settings,
    at: (Step, &str, &str),
    what: &str,
    got: &Known,
) {
    let (step, stage, size) = at;
    let id = format!("by size {stage} {} {what}", size.to_lowercase());
    let set = |value: &str| {
        cmd(&[
            "set-setting",
            "by-size",
            step.word(),
            stage,
            size,
            what,
            value,
        ])
    };
    if what == "effort" {
        match got {
            Ok(e) => Controls::pick(ui, b, &id, e, &SIZE_EFFORTS, None, set),
            Err(why) => red_pick(ui, b, &id, why, &SIZE_EFFORTS, set),
        }
        return;
    }
    let pairs = source_models(s, step);
    let list: Vec<String> = pairs.iter().map(|(label, _)| label.clone()).collect();
    let never: Vec<String> = pairs
        .iter()
        .filter(|(_, value)| stage == "review" && !review_model(value))
        .map(|(label, _)| label.clone())
        .collect();
    let key_of = |label: &str| {
        pairs
            .iter()
            .find(|(own, _)| own == label)
            .map_or_else(|| label.to_string(), |(_, value)| value.clone())
    };
    match got {
        Ok(value) => {
            let shown = pairs
                .iter()
                .find(|(_, own)| own == value)
                .map_or_else(|| value.clone(), |(label, _)| label.clone());
            Controls::pick_barred(
                ui,
                b,
                &id,
                &shown,
                &list,
                &Barred {
                    options: &never,
                    note: "never for a review",
                },
                |label| set(&key_of(label)),
            );
        }
        Err(why) => red_pick(ui, b, &id, why, &list, |label| set(&key_of(label))),
    }
}

fn by_size_hover(s: &Settings, stage: &str) -> String {
    let said = SIZES.map(|size| {
        let (alias, effort) = s.by_size.cell(Step::Subscription.word(), stage, size);
        format!("{size} {} {effort}", model(s, &alias))
    });
    format!(
        "By size, Claude subscription: {}. Set it under the table.",
        said.join(", ")
    )
}

fn runs_on_pick(ui: &mut Ui, b: &mut Board, s: &Settings, key: &str) {
    let id = format!("runs on {}", owner(key));
    let run = |label: &str| {
        cmd(&[
            "set-setting",
            owner(key),
            "runs_on",
            if label == "Cloud" { "cloud" } else { "mac" },
        ])
    };
    let words = ["This machine", "Cloud"];
    match lane_of(s, key).runs_on.clone() {
        Ok(place) => {
            let read = if place == RunsWhere::Cloud {
                "Cloud"
            } else {
                "This machine"
            };
            Controls::pick(ui, b, &id, read, &words, None, run);
        }
        Err(why) => red_pick(ui, b, &id, &why, &words, run),
    }
}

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

fn one_row(ui: &mut Ui, b: &mut Board, s: &Settings, w: Option<&Wide>) {
    let cols = w.map_or([60.0; 8], |w| one_cols(ui, w));
    let mut t = TableParts::striped(ui, ("settings", true));
    for c in &cols[..7] {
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
                "Runs on",
                "Workflows",
            ]
            .into_iter()
            .enumerate()
            {
                h.col(|ui| head_name(ui, name, i > 0));
            }
        })
        .body(|mut body| {
            for (key, lane) in RUNNERS {
                body.row(CONTROL_HIGH, |mut row| {
                    row.col(|ui| {
                        ui.label(row_name(ui, lane));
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
                            Sources::pick(ui, b, s, key);
                        });
                    });
                    row.col(|ui| {
                        sized(ui, or_none(w, |w| w.runs_on), |ui| {
                            runs_on_pick(ui, b, s, key);
                        });
                    });
                    row.col(|ui| {
                        ui.add_space(ui.spacing().button_padding.x);
                        workflows_switch(ui, b, s, key);
                    });
                });
            }
        });
}

fn two_rows(ui: &mut Ui, b: &mut Board, s: &Settings, w: Option<&Wide>) {
    let [runner, plan, build] = w.map_or([60.0; 3], |w| two_cols(ui, w));
    TableParts::striped(ui, ("settings", false))
        .column(Column::exact(runner))
        .column(Column::exact(plan))
        .column(Column::exact(build))
        .column(Column::remainder().clip(true))
        .header(HEAD_HIGH, |mut h| {
            for (i, name) in [
                "Runner",
                "Plan, model and effort",
                "Build, model and effort",
                "Source, runs on, workflows",
            ]
            .into_iter()
            .enumerate()
            {
                h.col(|ui| head_name(ui, name, i > 0));
            }
        })
        .body(|mut body| {
            for (key, lane) in RUNNERS {
                body.row(2.0 * CONTROL_HIGH + 8.0, |mut row| {
                    row.col(|ui| {
                        ui.label(row_name(ui, lane));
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
                    row.col(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            sized(ui, or_none(w, |w| w.source), |ui| {
                                Sources::pick(ui, b, s, key);
                            });
                            sized(ui, or_none(w, |w| w.runs_on), |ui| {
                                runs_on_pick(ui, b, s, key);
                            });
                            ui.horizontal(|ui| {
                                let t = theme::tokens(ui.ctx());
                                ui.add_space(ui.spacing().button_padding.x);
                                workflows_switch(ui, b, s, key);
                                ui.label(RichText::new("Workflows").color(t.text));
                            });
                        });
                    });
                });
            }
        });
}

pub(crate) fn model_key(s: &Settings, label: &str) -> String {
    if label == "By size" {
        return BY_SIZE.into();
    }
    s.models
        .iter()
        .find(|m| m.version == label)
        .map_or_else(|| label.to_string(), |m| m.alias.clone())
}

fn effort_value(label: &str) -> String {
    match label {
        "By size" => "by-size".into(),
        other => other.to_string(),
    }
}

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

pub(crate) fn model(s: &Settings, key: &str) -> String {
    if key == BY_SIZE {
        return effort(key);
    }
    s.models
        .iter()
        .find(|m| m.alias == key)
        .map_or_else(|| key.to_string(), |m| m.version.clone())
}

pub(crate) fn models(s: &Settings) -> Vec<String> {
    s.models.iter().map(|m| m.version.clone()).collect()
}

pub(crate) fn effort(e: &str) -> String {
    match e {
        "by-size" => "By size".to_string(),
        "" => "default".to_string(),
        e => e.to_string(),
    }
}
