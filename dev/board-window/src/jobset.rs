use crate::controls::{sized, widest_face, Controls};
use crate::read::settings as settings_of;
use crate::reader::settings::{job, JobSet, Settings, Source, JOBS, JOB_EFFORTS};
use crate::reader::sources::Pool;
use crate::run::cmd;
use crate::settings::{
    effort, head_name, model, model_key, models, models_for, red_pick, row_name, text_width,
};
use crate::sources::Sources;
use crate::tables::{inset, HEAD_HIGH};
use crate::theme::{regular, semibold, BODY, CONTROL_HIGH, TEXT3};
use crate::Board;
use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};

fn face_widths(ui: &Ui) -> Option<[f32; 3]> {
    let of = |f: &dyn Fn(&str) -> String| widest_face(ui.ctx(), JOBS.iter().map(|(k, ..)| f(k)));
    let head = |face: f32, words: &str| {
        face.max(text_width(ui, words, regular(BODY)) + ui.spacing().button_padding.x)
    };
    Some([
        head(of(&|k| format!("{k} model"))?, "Model"),
        head(of(&|k| format!("{k} effort"))?, "Effort"),
        head(of(&|k| format!("source {k}"))?, "Source"),
    ])
}

fn name_width(ui: &Ui) -> f32 {
    JOBS.iter()
        .fold(text_width(ui, "Job", regular(BODY)), |most, (_, n, _)| {
            most.max(text_width(ui, n, semibold(BODY)))
        })
}

pub fn settings(ui: &mut Ui, b: &mut Board) {
    let set = settings_of(&b.read);
    let room = ui.available_width();
    egui::ScrollArea::horizontal()
        .id_salt("jobs settings scroll")
        .show(ui, |ui| {
            ui.set_max_width(room);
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
                        for (i, n) in ["Job", "Model", "Effort", "Source", "When"]
                            .into_iter()
                            .enumerate()
                        {
                            h.col(|ui| head_name(ui, n, i > 0));
                        }
                    })
                    .body(|mut body| {
                        for (key, name_of, _) in JOBS {
                            body.row(CONTROL_HIGH, |mut row| {
                                row.col(|ui| {
                                    ui.label(row_name(name_of));
                                });
                                row.col(|ui| {
                                    sized(ui, faces[0], |ui| job_pick(ui, b, &set, key, "model"));
                                });
                                row.col(|ui| {
                                    sized(ui, faces[1], |ui| job_pick(ui, b, &set, key, "effort"));
                                });
                                row.col(|ui| {
                                    sized(ui, faces[2], |ui| Sources::pick(ui, b, &set, key));
                                });
                                row.col(|ui| match key {
                                    "docsweep" => drop(
                                        ui.label(RichText::new("after each release").color(TEXT3)),
                                    ),
                                    "groom" => {
                                        drop(ui.label(RichText::new("on news").color(TEXT3)));
                                    }
                                    "dig" => drop(
                                        ui.label(RichText::new("on a waiting topic").color(TEXT3)),
                                    ),
                                    "docsfull" | "finder" => {
                                        drop(ui.label(RichText::new("once a day").color(TEXT3)));
                                    }
                                    _ => drop(ui.label(RichText::new("on trouble").color(TEXT3))),
                                });
                            });
                        }
                    });
            });
        });
}

fn job_of<'a>(s: &'a Settings, key: &str) -> std::borrow::Cow<'a, JobSet> {
    s.jobs.get(key).map_or_else(
        || std::borrow::Cow::Owned(job(&serde_json::Map::new(), key)),
        std::borrow::Cow::Borrowed,
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Face {
    Pick { shown: String, options: Vec<String> },
    Red { why: String, options: Vec<String> },
    None,
}

pub const NO_EFFORT: &str = "This model takes no effort.";

fn on_agy(j: &JobSet) -> bool {
    j.source == Ok(Source::Antigravity)
}

pub fn model_face(s: &Settings, key: &str) -> Face {
    let j = job_of(s, key);
    let options = match &j.source {
        Ok(Source::Antigravity) => s
            .agy
            .names_of_without(Pool::Gemini, s.orders.excluded_of("antigravity")),
        Ok(Source::Api) => models_for(s, "api"),
        Ok(Source::Subscription) => models_for(s, "subscription"),
        _ => models(s),
    };
    match &j.model {
        Err(why) => Face::Red {
            why: why.clone(),
            options,
        },
        Ok(value) => {
            let named = s.agy.name_of(value).filter(|_| on_agy(&j));
            Face::Pick {
                shown: named.map_or_else(|| model(s, value), String::from),
                options,
            }
        }
    }
}

pub fn model_value(s: &Settings, key: &str, label: &str) -> String {
    match s.agy.value_of(label).filter(|_| on_agy(&job_of(s, key))) {
        Some(value) => value.to_string(),
        None => model_key(s, label),
    }
}

pub fn effort_face(s: &Settings, key: &str) -> Face {
    let j = job_of(s, key);
    let model = j.model.as_deref().ok().filter(|_| on_agy(&j));
    let Some(efforts) = model.and_then(|m| s.agy.efforts_of(m)) else {
        let options = JOB_EFFORTS.map(String::from).to_vec();
        return match &j.effort {
            Ok(e) => Face::Pick {
                shown: effort(e),
                options,
            },
            Err(why) => Face::Red {
                why: why.clone(),
                options,
            },
        };
    };
    match &j.effort {
        _ if efforts.is_empty() => Face::None,
        Err(why) => Face::Red {
            why: why.clone(),
            options: efforts.to_vec(),
        },
        Ok(e) if !efforts.contains(e) => {
            let name = model.and_then(|m| s.agy.name_of(m)).unwrap_or_default();
            Face::Red {
                why: format!("{name} has no effort \"{e}\""),
                options: efforts.to_vec(),
            }
        }
        Ok(e) => Face::Pick {
            shown: e.clone(),
            options: efforts.to_vec(),
        },
    }
}

pub fn fallback_hover(s: &Settings, key: &str) -> Option<String> {
    let why = s
        .agy
        .why_fallback
        .as_ref()
        .filter(|_| on_agy(&job_of(s, key)))?;
    Some(format!(
        "Antigravity's list could not be read ({why}). This is the fallback list."
    ))
}

fn job_pick(ui: &mut Ui, b: &mut Board, s: &Settings, key: &str, what: &str) {
    let id = format!("{key} {what}");
    let is_model = what == "model";
    let run = |label: &str| {
        cmd(&[
            "set-setting",
            key,
            what,
            &if is_model {
                model_value(s, key, label)
            } else {
                label.to_string()
            },
        ])
    };
    let fallback = fallback_hover(s, key);
    match if is_model {
        model_face(s, key)
    } else {
        effort_face(s, key)
    } {
        Face::Pick { shown, options } => {
            Controls::pick(ui, b, &id, &shown, &options, &[], fallback.as_deref(), run);
        }
        Face::Red { why, options } => red_pick(ui, b, &id, &why, &options, run),
        Face::None => {
            let face = ui.add_enabled_ui(false, |ui| {
                Controls::dropdown(ui, &id, "none", &[] as &[&str], &[])
            });
            face.response.on_disabled_hover_text(NO_EFFORT);
        }
    }
}
