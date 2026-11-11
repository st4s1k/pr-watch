// The Jobs card's Settings part (DECISIONS "Background Claude jobs are jobs, not runners", 2026-11-07; the maintainer,
// 2026-11-07: "I think we need a jobs section ... with a separate settings section"): one line for each of the four jobs,
// Groom, Docs sweep, Doctors and Errors triage, with its model, effort and source. Faces are one width a column, as the
// runners' Settings (settings.rs); a value the reader does not know is red as stored, the reason on hover.
use crate::controls::{pick, sized, widest_face};
use crate::read::settings as settings_of;
use crate::reader::settings::{job, JobSet, Settings, JOBS, JOB_EFFORTS};
use crate::run::cmd;
use crate::settings::{effort, head_name, model, model_key, models, red_pick, row_name, text_width};
use crate::sources::source_pick;
use crate::tables::{inset, HEAD_HIGH};
use crate::theme::{regular, semibold, BODY, CONTROL_HIGH};
use crate::Board;
use eframe::egui::{self, Align, Layout, Ui};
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

/// The Job column: as wide as its widest name
fn name_width(ui: &Ui) -> f32 {
    JOBS.iter().fold(text_width(ui, "Job", regular(BODY)), |most, (_, n, _)| most.max(text_width(ui, n, semibold(BODY))))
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
                .column(Column::remainder().clip(true))
                .header(HEAD_HIGH, |mut h| {
                    for (i, n) in ["Job", "Model", "Effort", "Source"].into_iter().enumerate() {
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
                            row.col(|ui| sized(ui, faces[2], |ui| source_pick(ui, b, &set, key)));
                        });
                    }
                });
        })
    });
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
