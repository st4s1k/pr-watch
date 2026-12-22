use crate::controls::{sized, widest_face, Barred, Controls};
use crate::jobset::NO_EFFORT;
use crate::reader::settings::{
    agy_claude_effort, agy_claude_model, review_model, Known, LaneSet, RunsWhere, Settings, Source,
    BY_SIZE, SIZE_EFFORTS,
};
use crate::reader::sources::{Pool, Step, Way};
use crate::run::{cmd, Cmd};
use crate::runners::RUNNERS;
use crate::session::chain::Chain;
use crate::sources::Sources;
use crate::tables::{head_cell, inset, HEAD_HIGH};
use crate::Board;
use eframe::egui::{self, FontId, Label, RichText, Ui};
use egui_extras::Column;
use prw_ui::tables::TableParts;
use prw_ui::theme::{self, regular, semibold, BODY, CONTROL_HIGH};

const INSET: f32 = 6.0;

struct LayoutPick {
    set: Settings,
    by_size_step: Option<Step>,
    any_runs_on: bool,
    any_workflows: bool,
    need: Option<f32>,
    room: f32,
    one: bool,
}

impl LayoutPick {
    fn of(ui: &Ui, b: &Board, over_by_size: bool) -> Self {
        let set = b.snap.settings.as_ref().clone();
        let by_size_step = over_by_size.then(|| picked_source(b, &set, BY_SIZE_SOURCE));
        let any_runs_on = RUNNERS.iter().any(|(k, _)| show_runs_on(&set, k));
        let any_workflows = RUNNERS.iter().any(|(k, _)| show_workflows(&set, k));
        let need = one_row_width(ui, &set, by_size_step, any_runs_on, any_workflows);
        let room = ui.available_width();
        let one = need.is_some_and(|need| need + INSET <= room);
        Self {
            set,
            by_size_step,
            any_runs_on,
            any_workflows,
            need,
            room,
            one,
        }
    }
}

pub fn settings(ui: &mut Ui, b: &mut Board) {
    let pick = LayoutPick::of(ui, b, true);
    let why = two_rows_why(pick.need, pick.room);
    egui::ScrollArea::horizontal()
        .id_salt(("settings scroll", pick.one))
        .show(ui, |ui| {
            ui.set_max_width(pick.room);
            inset(ui, |ui| {
                let w = wide(ui, &pick.set, pick.by_size_step, pick.any_runs_on);
                draw_runners(ui, b, &pick, w.as_ref());
                ui.add_space(BY_SIZE_GAP);
                let cols = w.map(|w| SizeCols::under_runners(ui, &w, pick.one));
                by_size_table(ui, b, &pick.set, &cols.unwrap_or_default());
            });
        });
    if let Some(why) = why {
        inset(ui, |ui| {
            let t = theme::tokens(ui.ctx());
            ui.add(Label::new(RichText::new(why).color(t.faint)).wrap());
        });
    }
}

pub fn runners_body(ui: &mut Ui, b: &mut Board) {
    let pick = LayoutPick::of(ui, b, false);
    let why = two_rows_why(pick.need, pick.room);
    egui::ScrollArea::horizontal()
        .id_salt(("settings runners scroll", pick.one))
        .show(ui, |ui| {
            ui.set_max_width(pick.room);
            inset(ui, |ui| {
                let w = wide(ui, &pick.set, pick.by_size_step, pick.any_runs_on);
                draw_runners(ui, b, &pick, w.as_ref());
            });
        });
    if let Some(why) = why {
        inset(ui, |ui| {
            let t = theme::tokens(ui.ctx());
            ui.add(Label::new(RichText::new(why).color(t.faint)).wrap());
        });
    }
}

pub fn by_size_body(ui: &mut Ui, b: &mut Board) {
    let set = b.snap.settings.as_ref().clone();
    let room = ui.available_width();
    egui::ScrollArea::horizontal()
        .id_salt("settings by size scroll")
        .show(ui, |ui| {
            ui.set_max_width(room);
            inset(ui, |ui| {
                let step = picked_source(b, &set, BY_SIZE_SOURCE);
                let cols = size_widths(ui, &set, step).map(|sizes| SizeCols::alone(ui, sizes));
                by_size_table(ui, b, &set, &cols.unwrap_or_default());
            });
        });
}

fn draw_runners(ui: &mut Ui, b: &mut Board, pick: &LayoutPick, w: Option<&Wide>) {
    if pick.one {
        one_row(ui, b, &pick.set, w, pick.any_runs_on, pick.any_workflows);
    } else {
        two_rows(
            ui,
            b,
            &pick.set,
            w,
            pick.any_runs_on,
            pick.any_workflows,
            pick.room,
        );
    }
}

pub fn two_rows_why(need: Option<f32>, room: f32) -> Option<String> {
    let need = need.filter(|need| need + INSET > room)?;
    Some(format!("Two lines a runner. One line needs {:.0} pt, this pane has {room:.0}. Make it wider for one line.", need + INSET))
}

fn one_row_width(
    ui: &Ui,
    s: &Settings,
    by_size_step: Option<Step>,
    any_runs_on: bool,
    any_workflows: bool,
) -> Option<f32> {
    let w = wide(ui, s, by_size_step, any_runs_on)?;
    let cols = one_cols(ui, &w, any_runs_on, any_workflows);
    let gaps = f32::from(u8::try_from(cols.len().saturating_sub(1)).unwrap_or(0));
    Some(cols.iter().sum::<f32>() + ui.spacing().item_spacing.x * gaps)
}

struct Wide {
    runner: f32,
    plan_model: f32,
    plan_effort: f32,
    build_model: f32,
    build_effort: f32,
    source: f32,
    runs_on: f32,
    sizes: [f32; 4],
}

fn size_cell_floor(ui: &Ui, s: &Settings, step: Step, size: &str) -> f32 {
    let pad = 2.0 * ui.spacing().button_padding.x + ui.spacing().icon_spacing + 12.0;
    ["plan", "build", "review"]
        .into_iter()
        .filter_map(|stage| s.by_size.stage(step.word(), stage, size))
        .flat_map(|cell| {
            let model_label = match &cell.model {
                Ok(v) => model_label_for(s, step, v),
                Err(_) => String::new(),
            };
            let effort_label = match &cell.effort {
                Ok(v) if matches!(step, Step::Agy(Pool::Claude, _)) => {
                    agy_claude_effort(v).to_string()
                }
                Ok(v) => v.clone(),
                Err(_) => String::new(),
            };
            [model_label, effort_label]
        })
        .filter(|w| !w.is_empty())
        .map(|w| text_width(ui, &w, regular(BODY)) + pad)
        .fold(0.0, f32::max)
}

fn size_widths(ui: &Ui, s: &Settings, step: Step) -> Option<[f32; 4]> {
    let size = |i: usize| {
        let salts = ["plan", "build", "review"]
            .iter()
            .filter(|st| i > 0 || **st != "review")
            .flat_map(|st| {
                ["model", "effort"].map(|what| {
                    egui::IdSalt::new(format!("by size {st} {} {what}", SIZES[i].to_lowercase()))
                })
            });
        Some(widest_face(ui.ctx(), salts)?.max(size_cell_floor(ui, s, step, SIZES[i])))
    };
    Some([size(0)?, size(1)?, size(2)?, size(3)?])
}

fn wide(ui: &Ui, s: &Settings, by_size_step: Option<Step>, any_runs_on: bool) -> Option<Wide> {
    let ctx = ui.ctx();
    let widest = |salts: Vec<egui::IdSalt>| widest_face(ctx, salts);
    let runners = |f: &dyn Fn(&str) -> egui::IdSalt| {
        RUNNERS.iter().map(|(k, _)| f(owner(k))).collect::<Vec<_>>()
    };
    let sizes = by_size_step.map_or(Some([0.0; 4]), |step| size_widths(ui, s, step))?;
    let runner = RUNNERS
        .iter()
        .fold(text_width(ui, "Runner", regular(BODY)), |m, (_, n)| {
            m.max(text_width(ui, n, semibold(BODY)))
        });
    let runs_on = if any_runs_on {
        let salts = RUNNERS
            .iter()
            .filter(|(k, _)| show_runs_on(s, k))
            .map(|(k, _)| egui::IdSalt::new(format!("runs on {}", owner(k))))
            .collect();
        widest(salts)?
    } else {
        0.0
    };
    Some(Wide {
        runner,
        plan_model: widest(runners(&|o| egui::IdSalt::new(format!("{o} plan model"))))?
            .max(sizes[0]),
        plan_effort: widest(runners(&|o| egui::IdSalt::new(format!("{o} plan effort"))))?
            .max(sizes[1]),
        build_model: widest(runners(&|o| egui::IdSalt::new(format!("{o} build model"))))?
            .max(sizes[2]),
        build_effort: widest(runners(&|o| egui::IdSalt::new(format!("{o} build effort"))))?
            .max(sizes[3]),
        source: widest(runners(&|o| egui::IdSalt::new(format!("source {o}"))))?,
        runs_on,
        sizes,
    })
}

fn col(ui: &Ui, faces: f32, head: &str) -> f32 {
    faces.max(text_width(ui, head, regular(BODY)) + ui.spacing().button_padding.x)
}

fn one_cols(ui: &Ui, w: &Wide, any_runs_on: bool, any_workflows: bool) -> Vec<f32> {
    let mut cols = vec![
        w.runner,
        col(ui, w.plan_model, "Plan model"),
        col(ui, w.plan_effort, "Plan effort"),
        col(ui, w.build_model, "Build model"),
        col(ui, w.build_effort, "Build effort"),
        col(ui, w.source, "Source"),
    ];
    if any_runs_on {
        cols.push(col(ui, w.runs_on, "Runs on"));
    }
    if any_workflows {
        cols.push(col(ui, SWITCH_WIDE, "Workflows"));
    }
    cols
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

fn lane_step(s: &Settings, key: &str, stage: &str) -> Step {
    let (step, _) = s.first_step(key, stage, "M", jiff::Timestamp::now());
    match lane_of(s, key).source {
        Ok(Source::Antigravity) if !matches!(step, Step::Agy(..)) => s
            .orders
            .of(Chain::stage(stage))
            .iter()
            .copied()
            .find(|st| matches!(st, Step::Agy(..)))
            .unwrap_or(Step::Agy(Pool::Claude, Way::Subscription)),
        Ok(Source::Api) if step != Step::Api => Step::Api,
        _ => step,
    }
}

fn show_runs_on(s: &Settings, key: &str) -> bool {
    lane_step(s, key, "build") == Step::Subscription
}

fn show_workflows(s: &Settings, key: &str) -> bool {
    !lane_step(s, key, "build").is_agy()
}

fn agy_efforts(s: &Settings, model: &str) -> Vec<String> {
    s.agy.efforts_of(model).map_or_else(
        || ["low", "medium", "high"].map(String::from).to_vec(),
        <[String]>::to_vec,
    )
}

fn model_label_for(s: &Settings, step: Step, value: &str) -> String {
    if value == BY_SIZE {
        return effort(value);
    }
    if !matches!(step, Step::Agy(..)) {
        return model(s, value);
    }
    let pairs = source_models(s, step);
    let mapped = if matches!(step, Step::Agy(Pool::Claude, _)) {
        agy_claude_model(value)
    } else {
        value
    };
    pairs
        .iter()
        .find(|(_, own)| own == value || own == mapped)
        .map_or_else(
            || s.agy.name_of(mapped).unwrap_or(mapped).to_string(),
            |(label, _)| label.clone(),
        )
}

fn model_key_for(s: &Settings, step: Step, label: &str) -> String {
    if label == "By size" {
        return BY_SIZE.into();
    }
    if !matches!(step, Step::Agy(..)) {
        return model_key(s, label);
    }
    source_models(s, step)
        .into_iter()
        .find(|(own, _)| own == label)
        .map_or_else(
            || s.agy.value_of(label).unwrap_or(label).to_string(),
            |(_, value)| value,
        )
}

fn plan_pick(ui: &mut Ui, b: &mut Board, s: &Settings, key: &str, part: &str, what: &str) {
    let lane = lane_of(s, key);
    let stage = if part == "plan" {
        &lane.plan
    } else {
        &lane.build
    };
    let step = lane_step(s, key, part);
    let id = format!("{} {part} {what}", owner(key));
    let run = |value: &str| cmd(&["set-setting", owner(key), &format!("{part}.{what}"), value]);
    let got = if what == "model" {
        &stage.model
    } else {
        &stage.effort
    };
    let pairs = source_models(s, step);
    let gemini = matches!(step, Step::Agy(Pool::Gemini, _));
    if what == "model" {
        let mut list: Vec<String> = pairs.iter().map(|(label, _)| label.clone()).collect();
        list.insert(0, effort(BY_SIZE));
        let ignored = gemini
            && matches!(got, Ok(v) if v != BY_SIZE && !pairs.iter().any(|(_, own)| own == v));
        let hover = matches!(got, Ok(v) if b.picks.get(&id).map_or(v == BY_SIZE || ignored, |p| p == "By size"))
            .then(|| by_size_hover(s, step, part));
        match got {
            Ok(alias) => {
                let shown = if ignored {
                    effort(BY_SIZE)
                } else {
                    model_label_for(s, step, alias)
                };
                Controls::pick(ui, b, &id, &shown, &list, hover.as_deref(), |label| {
                    run(&model_key_for(s, step, label))
                });
            }
            Err(why) => red_pick(ui, b, &id, why, &list, |label| {
                run(&model_key_for(s, step, label))
            }),
        }
    } else if matches!(step, Step::Agy(..)) {
        let active_model = match stage.model.as_deref() {
            Ok(m) if m != BY_SIZE && pairs.iter().any(|(_, own)| own == m) => m.to_string(),
            Ok(m) if m != BY_SIZE && matches!(step, Step::Agy(Pool::Claude, _)) => {
                agy_claude_model(m).to_string()
            }
            _ => s.by_size.cell(step.word(), part, "M").0,
        };
        let efforts = agy_efforts(s, &active_model);
        let mut list = vec![effort(BY_SIZE)];
        list.extend(efforts.iter().cloned());
        let ignored =
            gemini && matches!(got, Ok(v) if v != BY_SIZE && !efforts.iter().any(|e| e == v));
        let hover = matches!(got, Ok(v) if b.picks.get(&id).map_or(v == BY_SIZE || ignored, |p| p == "By size"))
            .then(|| by_size_hover(s, step, part));
        match got {
            Ok(e) => {
                let shown = if ignored {
                    effort(BY_SIZE)
                } else if matches!(step, Step::Agy(Pool::Claude, _))
                    && e != BY_SIZE
                    && !efforts.iter().any(|x| x == e)
                {
                    agy_claude_effort(e).to_string()
                } else {
                    effort(e)
                };
                Controls::pick(ui, b, &id, &shown, &list, hover.as_deref(), |label| {
                    run(&effort_value(label))
                });
            }
            Err(why) => red_pick(ui, b, &id, why, &list, |label| run(&effort_value(label))),
        }
    } else {
        let hover =
            matches!(got, Ok(v) if b.picks.get(&id).map_or(v == BY_SIZE, |p| p == "By size"))
                .then(|| by_size_hover(s, step, part));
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
    ui.add(Label::new(RichText::new(name).color(t.faint)).truncate());
}

const SIZES: [&str; 4] = ["S", "M", "L", "XL"];
const STACK_GAP: f32 = 4.0;
pub const BY_SIZE_MODEL_LABEL: &str = "Model";
pub const BY_SIZE_EFFORT_LABEL: &str = "Effort";

const BY_SIZE_HEADING: &str =
    "The model and effort a plan or build session takes when its runner's model or effort is By size, for each item size. The Review row holds the review after an M, L or XL build.";

const BY_SIZE_GAP: f32 = 20.0;
const BY_SIZE_STAGES: [(&str, &str); 3] =
    [("plan", "Plan"), ("build", "Build"), ("review", "Review")];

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

struct SizeCols {
    first: f32,
    label: f32,
    cols: [f32; 3],
    faces: [f32; 4],
}

impl Default for SizeCols {
    fn default() -> Self {
        Self {
            first: 60.0,
            label: 48.0,
            cols: [60.0; 3],
            faces: [0.0; 4],
        }
    }
}

impl SizeCols {
    fn label_width(ui: &Ui) -> f32 {
        text_width(ui, BY_SIZE_MODEL_LABEL, regular(BODY)).max(text_width(
            ui,
            BY_SIZE_EFFORT_LABEL,
            regular(BODY),
        )) + ui.spacing().button_padding.x
    }

    fn under_runners(ui: &Ui, w: &Wide, one: bool) -> Self {
        let label = Self::label_width(ui);
        let first = w.runner - label - ui.spacing().item_spacing.x;
        if one {
            let c = one_cols(ui, w, false, false);
            return Self {
                first,
                label,
                cols: [c[1], c[2], c[3]],
                faces: [w.plan_model, w.plan_effort, w.build_model, w.build_effort],
            };
        }
        let c = two_cols(ui, w);
        let source_w = w.source.max(w.sizes[2]);
        Self {
            first,
            label,
            cols: [c[1], c[2], col(ui, source_w, "Source")],
            faces: [stack(w, true), stack(w, false), source_w, w.build_effort],
        }
    }

    fn alone(ui: &Ui, sizes: [f32; 4]) -> Self {
        Self {
            first: BY_SIZE_STAGES
                .iter()
                .map(|(_, name)| text_width(ui, name, semibold(BODY)))
                .fold(text_width(ui, "By size", semibold(BODY)), f32::max),
            label: Self::label_width(ui),
            cols: [sizes[0], sizes[1], sizes[2]],
            faces: sizes,
        }
    }
}

fn by_size_table(ui: &mut Ui, b: &mut Board, s: &Settings, wide: &SizeCols) {
    let step = picked_source(b, s, BY_SIZE_SOURCE);
    source_pick(ui, b, s, BY_SIZE_SOURCE, "by size ", step);
    let SizeCols {
        first,
        label: label_w,
        cols,
        faces,
    } = *wide;
    ui.scope(|ui| {
        TableParts::striped(ui, ("by size", "across"))
            .column(Column::exact(first))
            .column(Column::exact(label_w))
            .column(Column::exact(cols[0]))
            .column(Column::exact(cols[1]))
            .column(Column::exact(cols[2]))
            .column(Column::remainder().at_least(faces[3]).clip(true))
            .header(HEAD_HIGH, |mut h| {
                h.col(|ui| {
                    let t = theme::tokens(ui.ctx());
                    head_cell(ui);
                    ui.label(RichText::new("By size").font(semibold(BODY)).color(t.muted))
                        .on_hover_text(BY_SIZE_HEADING);
                });
                h.col(|_| {});
                for size in SIZES {
                    h.col(|ui| head_name(ui, size, true));
                }
            })
            .body(|mut body| {
                for (stage, name) in BY_SIZE_STAGES {
                    body.row(2.0 * CONTROL_HIGH + 8.0, |mut row| {
                        row.col(|ui| {
                            ui.label(row_name(ui, name));
                        });
                        row.col(|ui| {
                            let t = theme::tokens(ui.ctx());
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = STACK_GAP;
                                for label in [BY_SIZE_MODEL_LABEL, BY_SIZE_EFFORT_LABEL] {
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(label_w, CONTROL_HIGH),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.label(RichText::new(label).color(t.faint));
                                        },
                                    );
                                }
                            });
                        });
                        for (i, size) in SIZES.into_iter().enumerate() {
                            row.col(|ui| cell_picks(ui, b, s, step, stage, size, faces[i]));
                        }
                    });
                }
            });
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
        if matches!(step, Step::Agy(..)) {
            let cell_model = s.by_size.cell(step.word(), stage, size).0;
            let efforts = agy_efforts(s, &cell_model);
            if efforts.is_empty() {
                let face = ui.add_enabled_ui(false, |ui| {
                    Controls::dropdown(ui, &id, "none", &[] as &[&str], &[])
                });
                face.response.on_disabled_hover_text(NO_EFFORT);
                return;
            }
            match got {
                Ok(e) => {
                    let shown = if matches!(step, Step::Agy(Pool::Claude, _))
                        && !efforts.iter().any(|x| x == e)
                    {
                        agy_claude_effort(e)
                    } else {
                        e.as_str()
                    };
                    Controls::pick(ui, b, &id, shown, &efforts, None, set);
                }
                Err(why) => red_pick(ui, b, &id, why, &efforts, set),
            }
            return;
        }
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
            let shown = model_label_for(s, step, value);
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

fn by_size_hover(s: &Settings, step: Step, stage: &str) -> String {
    let said = SIZES.map(|size| {
        let (alias, effort) = s.by_size.cell(step.word(), stage, size);
        let eff = if matches!(step, Step::Agy(Pool::Claude, _)) {
            agy_claude_effort(&effort)
        } else {
            effort.as_str()
        };
        format!("{size} {} {eff}", model_label_for(s, step, &alias))
    });
    format!(
        "By size, {}: {}. Set it in By size.",
        step.label(),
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

fn one_row(
    ui: &mut Ui,
    b: &mut Board,
    s: &Settings,
    w: Option<&Wide>,
    any_runs_on: bool,
    any_workflows: bool,
) {
    let col_count = 6 + usize::from(any_runs_on) + usize::from(any_workflows);
    let cols = w.map_or_else(
        || vec![60.0; col_count],
        |w| one_cols(ui, w, any_runs_on, any_workflows),
    );
    ui.scope(|ui| {
        let mut t = TableParts::striped(ui, ("settings", true, any_runs_on, any_workflows));
        for c in &cols[..cols.len() - 1] {
            t = t.column(Column::exact(*c));
        }
        let mut heads = vec![
            "Runner",
            "Plan model",
            "Plan effort",
            "Build model",
            "Build effort",
            "Source",
        ];
        if any_runs_on {
            heads.push("Runs on");
        }
        if any_workflows {
            heads.push("Workflows");
        }
        t.column(Column::remainder().clip(true))
            .header(HEAD_HIGH, |mut h| {
                for (i, name) in heads.iter().enumerate() {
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
                            row.col(|ui| {
                                sized(ui, wide, |ui| plan_pick(ui, b, s, key, part, what));
                            });
                        }
                        row.col(|ui| {
                            sized(ui, or_none(w, |w| w.source), |ui| {
                                Sources::pick(ui, b, s, key);
                            });
                        });
                        if any_runs_on {
                            row.col(|ui| {
                                if show_runs_on(s, key) {
                                    sized(ui, or_none(w, |w| w.runs_on), |ui| {
                                        runs_on_pick(ui, b, s, key);
                                    });
                                }
                            });
                        }
                        if any_workflows {
                            row.col(|ui| {
                                if show_workflows(s, key) {
                                    ui.add_space(ui.spacing().button_padding.x);
                                    workflows_switch(ui, b, s, key);
                                }
                            });
                        }
                    });
                }
            });
    });
}

fn two_rows(
    ui: &mut Ui,
    b: &mut Board,
    s: &Settings,
    w: Option<&Wide>,
    any_runs_on: bool,
    any_workflows: bool,
    room: f32,
) {
    let [runner, full_plan, full_build] = w.map_or([60.0; 3], |w| two_cols(ui, w));
    let source_w = or_none(w, |w| w.source.max(w.sizes[2]));
    let full_need = runner + full_plan + full_build + source_w + ui.spacing().item_spacing.x * 3.0;
    let short_heads = full_need > room - INSET;
    let (plan_head, build_head, plan, build) = if short_heads {
        (
            "Plan",
            "Build",
            w.map_or(60.0, |w| col(ui, stack(w, true), "Plan")),
            w.map_or(60.0, |w| col(ui, stack(w, false), "Build")),
        )
    } else {
        (
            "Plan, model and effort",
            "Build, model and effort",
            full_plan,
            full_build,
        )
    };
    let mut tail_parts = vec!["Source"];
    if any_runs_on {
        tail_parts.push("runs on");
    }
    if any_workflows {
        tail_parts.push("workflows");
    }
    let tail_head = tail_parts.join(", ");
    ui.scope(|ui| {
        TableParts::striped(ui, ("settings", false, any_runs_on, any_workflows))
            .column(Column::exact(runner).clip(true))
            .column(Column::exact(plan).clip(true))
            .column(Column::exact(build).clip(true))
            .column(Column::remainder().clip(true))
            .header(HEAD_HIGH, |mut h| {
                for (i, name) in ["Runner", plan_head, build_head, tail_head.as_str()]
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
                                sized(ui, source_w, |ui| {
                                    Sources::pick(ui, b, s, key);
                                });
                                if show_runs_on(s, key) {
                                    sized(ui, or_none(w, |w| w.runs_on), |ui| {
                                        runs_on_pick(ui, b, s, key);
                                    });
                                }
                                if show_workflows(s, key) {
                                    ui.horizontal(|ui| {
                                        let t = theme::tokens(ui.ctx());
                                        ui.add_space(ui.spacing().button_padding.x);
                                        workflows_switch(ui, b, s, key);
                                        ui.label(RichText::new("Workflows").color(t.text));
                                    });
                                }
                            });
                        });
                    });
                }
            });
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

pub(crate) fn effort(e: &str) -> String {
    match e {
        "by-size" => "By size".to_string(),
        "" => "default".to_string(),
        e => e.to_string(),
    }
}
