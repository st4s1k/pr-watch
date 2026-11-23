// The Jobs card's Settings part (DECISIONS "Background Claude jobs are jobs, not runners", 2026-11-07; the maintainer,
// 2026-11-07: "I think we need a jobs section ... with a separate settings section"): one line for each of the five Claude jobs,
// Groom, Docs sweep, Doctors, Errors triage and Refactor finder, with its model, effort, source and When ("on news" for Groom, "in each release" for the Docs sweep, "on trouble" for the doctors
// and the triage, "once a day" for the finder: none has a time). Under it a table of its
// own, Timer and When, for the Windows and Linux check, which has no model, effort or
// source. A When line that croner refuses has a red frame and its words on hover, and is not written; Enter or leaving the field
// writes a line that is right and changed (`set-setting <job> when <line>`, an empty line is Off). Faces are one width a column, as the
// runners' Settings (settings.rs); a value the reader does not know is red as stored, the reason on hover. A job whose
// Source is Antigravity picks from agy's own models and that model's efforts (the maintainer, 2026-11-08: "when antigravity
// is chosen, show in models all antigravity models, and in effort all antigravity efforts"): `model_face` and
// `effort_face` decide what a picker shows, and `job_pick` draws it.
use crate::controls::{sized, widest_face, Controls};
use crate::read::settings as settings_of;
use crate::reader::jobclock::{JobClock, TIMED};
use crate::reader::settings::{job, JobSet, Settings, Source, JOBS, JOB_EFFORTS, TIMERS};
use crate::run::cmd;
use crate::settings::{effort, head_name, model, model_key, models, models_for, red_pick, row_name, text_width};
use crate::sources::Sources;
use crate::tables::{inset, HEAD_HIGH};
use crate::theme::{regular, semibold, BODY, CONTROL_HIGH, RED, TEXT3};
use crate::Board;
use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};

/// The faces' widths of Model, Effort and Source, by what was drawn once, None until every face has been (their natural
/// width, never the widened one: controls.rs `face`); each as wide as its name needs
fn face_widths(ui: &Ui) -> Option<[f32; 3]> {
    let of = |f: &dyn Fn(&str) -> String| widest_face(ui.ctx(), JOBS.iter().map(|(k, ..)| f(k)));
    let head = |face: f32, words: &str| face.max(text_width(ui, words, regular(BODY)) + ui.spacing().button_padding.x);
    Some([
        head(of(&|k| format!("{k} model"))?, "Model"),
        head(of(&|k| format!("{k} effort"))?, "Effort"),
        head(of(&|k| format!("source {k}"))?, "Source"),
    ])
}

/// The first column of both tables (Job and Timer): as wide as the widest name of either list
fn name_width(ui: &Ui) -> f32 {
    let names = JOBS.iter().map(|(_, n, _)| *n).chain(TIMERS.iter().map(|(_, n)| *n));
    names.fold(text_width(ui, "Timer", regular(BODY)), |most, n| most.max(text_width(ui, n, semibold(BODY))))
}

/// A When line's field: wide enough for "15 12 * * *" and a few more
const WHEN_WIDE: f32 = 120.0;

/// A job's When cell: the cron line as a field (the draft kept in egui's own memory while it has the focus), croner's words
/// beside it. A draft croner refuses has a red frame and its words on hover; Enter or leaving the field writes a line that is
/// right and changed. A stored line that croner refuses shows empty and red, with why on hover
fn when_cell(ui: &mut Ui, b: &mut Board, set: &Settings, key: &str) {
    let id = format!("when {key}");
    let (stored, bad_stored) = match set.when.get(key) {
        Some(Err(why)) => (String::new(), Some(why.clone())),
        Some(Ok(line)) => (line.clone(), None),
        None => (JobClock::default_line(key).to_string(), None),
    };
    let stored = b.picks.get(&id).cloned().unwrap_or(stored); // what was just written, till the read has it
    let draft = egui::Id::unique(("board-window-when", key));
    let editing = ui.memory(|m| m.has_focus(draft));
    let mut text = if editing { ui.data(|d| d.get_temp::<String>(draft)).unwrap_or_else(|| stored.clone()) } else { stored.clone() };
    let parsed = JobClock::parse(&text);
    let refused = parsed.as_ref().err().map(|why| why.to_string()).or(bad_stored.filter(|_| !editing && b.picks.get(&id).is_none()));
    let mut stroke = ui.visuals().widgets.inactive.bg_stroke;
    if refused.is_some() {
        stroke = egui::Stroke::new(1.0, RED);
    }
    let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(4, 1)).corner_radius(3).stroke(stroke);
    let field = egui::TextEdit::singleline(&mut text).id(draft).frame(frame).desired_width(WHEN_WIDE).hint_text("Off");
    let res: egui::Response = (*field.show(ui).response).clone();
    if let Some(why) = &refused {
        res.clone().on_hover_text(why);
    }
    if res.has_focus() {
        ui.data_mut(|d| d.insert_temp(draft, text.clone()));
    }
    if res.lost_focus() {
        ui.data_mut(|d| d.remove_temp::<String>(draft));
        let line = text.trim();
        if parsed.is_ok() && line != stored {
            b.press(&format!("{id}: {line}"), cmd(&["set-setting", key, "when", line]));
            b.picks.insert(id, line.to_string());
        }
    }
    match &parsed {
        Ok(Some(cron)) => ui.add(egui::Label::new(RichText::new(cron.describe()).color(TEXT3)).truncate()),
        Ok(None) => ui.label(RichText::new("Off").color(TEXT3)),
        Err(_) => ui.label(""),
    };
}

/// The jobs' settings: Job, Model, Effort and Source, a line a job
pub fn settings(ui: &mut Ui, b: &mut Board) {
    let set = settings_of(&b.read);
    let room = ui.available_width();
    egui::ScrollArea::horizontal().id_salt("jobs settings scroll").show(ui, |ui| {
        ui.set_max_width(room); // the last column takes what is left of the card, not of an endless scroll
        inset(ui, |ui| {
            let known = face_widths(ui);
            let faces = known.unwrap_or([0.0; 3]);
            let name = name_width(ui);
            TableBuilder::new(ui)
                .id_salt("jobs settings")
                .vscroll(false)
                .striped(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::exact(name))
                .column(Column::exact(known.map_or(60.0, |f| f[0])))
                .column(Column::exact(known.map_or(60.0, |f| f[1])))
                .column(Column::exact(known.map_or(60.0, |f| f[2])))
                .column(Column::remainder().clip(true))
                .header(HEAD_HIGH, |mut h| {
                    for (i, n) in ["Job", "Model", "Effort", "Source", "When"].into_iter().enumerate() {
                        h.col(|ui| head_name(ui, n, i > 0));
                    }
                })
                .body(|mut body| {
                    for (key, name_of, _) in JOBS {
                        body.row(CONTROL_HIGH, |mut row| {
                            row.col(|ui| {
                                ui.label(row_name(name_of));
                            });
                            row.col(|ui| sized(ui, faces[0], |ui| job_pick(ui, b, &set, key, "model")));
                            row.col(|ui| sized(ui, faces[1], |ui| job_pick(ui, b, &set, key, "effort")));
                            row.col(|ui| sized(ui, faces[2], |ui| Sources::pick(ui, b, &set, key)));
                            row.col(|ui| match key {
                                "docsweep" => drop(ui.label(RichText::new("in each release").color(TEXT3))), // no time: it runs inside each release
                                "groom" => drop(ui.label(RichText::new("on news").color(TEXT3))), // no time: it starts on news and weekly
                                "finder" => drop(ui.label(RichText::new("once a day").color(TEXT3))), // no time: it starts at the watchdog's daily look
                                _ => drop(ui.label(RichText::new("on trouble").color(TEXT3))), // no time: they start on their cause
                            });
                        });
                    }
                });
            timers(ui, b, &set, name);
        })
    });
}

/// The timers' table under the jobs': Timer and When, the Timer column as wide as the Job column above
fn timers(ui: &mut Ui, b: &mut Board, set: &Settings, name: f32) {
    ui.add_space(6.0);
    TableBuilder::new(ui)
        .id_salt("jobs timers")
        .vscroll(false)
        .striped(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::exact(name))
        .column(Column::remainder().clip(true))
        .header(HEAD_HIGH, |mut h| {
            for (i, n) in ["Timer", "When"].into_iter().enumerate() {
                h.col(|ui| head_name(ui, n, i > 0));
            }
        })
        .body(|mut body| {
            for (key, name_of) in TIMERS.into_iter().filter(|(key, _)| TIMED.iter().any(|(k, _)| k == key)) {
                body.row(CONTROL_HIGH, |mut row| {
                    row.col(|ui| {
                        ui.label(row_name(name_of));
                    });
                    row.col(|ui| when_cell(ui, b, set, key));
                });
            }
        });
}

/// A background job's settings; its fallback when the read has none for its key
fn job_of<'a>(s: &'a Settings, key: &str) -> std::borrow::Cow<'a, JobSet> {
    s.jobs
        .get(key)
        .map_or_else(|| std::borrow::Cow::Owned(job(&serde_json::Map::new(), key)), std::borrow::Cow::Borrowed)
}

/// What a picker shows: a value and its list, a stored value that is not right (red as stored, why on hover, the list
/// to pick from), or nothing to pick (the word "none", greyed)
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Face {
    Pick { shown: String, options: Vec<String> },
    Red { why: String, options: Vec<String> },
    None,
}

/// What the Effort of a model with no efforts says on hover
pub const NO_EFFORT: &str = "This model takes no effort.";

fn on_agy(j: &JobSet) -> bool {
    j.source == Ok(Source::Antigravity)
}

/// A job's Model: Claude Code's names; on Antigravity the names agy gives, each once (a stored value agy does not list
/// shows as it would on Claude)
pub fn model_face(s: &Settings, key: &str) -> Face {
    let j = job_of(s, key);
    let options = match &j.source {
        Ok(Source::Antigravity) => s.agy.names_without(s.orders.excluded_of("antigravity")),
        Ok(Source::Api) => models_for(s, "api"),
        Ok(Source::Subscription) => models_for(s, "subscription"),
        _ => models(s),
    };
    match &j.model {
        Err(why) => Face::Red { why: why.clone(), options },
        Ok(value) => {
            let named = s.agy.name_of(value).filter(|_| on_agy(&j));
            Face::Pick { shown: named.map_or_else(|| model(s, value), String::from), options }
        }
    }
}

/// The value a pick of the Model's `label` stores: agy's value, whole, on Antigravity; else Claude Code's alias
pub fn model_value(s: &Settings, key: &str, label: &str) -> String {
    match s.agy.value_of(label).filter(|_| on_agy(&job_of(s, key))) {
        Some(value) => value.to_string(),
        None => model_key(s, label),
    }
}

/// A job's Effort: Claude Code's efforts; on Antigravity the efforts agy gives for the job's model: none of them is no
/// picker, and a stored effort the model lacks is red as stored, never swapped. A model agy does not list keeps Claude's
pub fn effort_face(s: &Settings, key: &str) -> Face {
    let j = job_of(s, key);
    let model = j.model.as_deref().ok().filter(|_| on_agy(&j));
    let Some(efforts) = model.and_then(|m| s.agy.efforts_of(m)) else {
        let options = JOB_EFFORTS.map(String::from).to_vec();
        return match &j.effort {
            Ok(e) => Face::Pick { shown: effort(e), options },
            Err(why) => Face::Red { why: why.clone(), options },
        };
    };
    match &j.effort {
        _ if efforts.is_empty() => Face::None,
        Err(why) => Face::Red { why: why.clone(), options: efforts.to_vec() },
        Ok(e) if !efforts.contains(e) => {
            let name = model.and_then(|m| s.agy.name_of(m)).unwrap_or_default();
            Face::Red { why: format!("{name} has no effort \"{e}\""), options: efforts.to_vec() }
        }
        Ok(e) => Face::Pick { shown: e.clone(), options: efforts.to_vec() },
    }
}

/// What both pickers of a job on Antigravity say on hover while the list is the one in code, not agy's
pub fn fallback_hover(s: &Settings, key: &str) -> Option<String> {
    let why = s.agy.why_fallback.as_ref().filter(|_| on_agy(&job_of(s, key)))?;
    Some(format!("Antigravity's list could not be read ({why}). This is the fallback list."))
}

/// A dropdown of a background job's model or effort (no By size)
fn job_pick(ui: &mut Ui, b: &mut Board, s: &Settings, key: &str, what: &str) {
    let id = format!("{key} {what}");
    let is_model = what == "model";
    let run = |label: &str| cmd(&["set-setting", key, what, &if is_model { model_value(s, key, label) } else { label.to_string() }]);
    let fallback = fallback_hover(s, key);
    match if is_model { model_face(s, key) } else { effort_face(s, key) } {
        Face::Pick { shown, options } => Controls::pick(ui, b, &id, &shown, &options, &[], fallback.as_deref(), run),
        Face::Red { why, options } => red_pick(ui, b, &id, &why, &options, run), // its own reason on hover
        Face::None => {
            // the same face, greyed, so the column keeps its one width; nothing to pick, so no command
            let face = ui.add_enabled_ui(false, |ui| Controls::dropdown(ui, &id, "none", &[] as &[&str], &[]));
            face.response.on_disabled_hover_text(NO_EFFORT);
        }
    }
}
