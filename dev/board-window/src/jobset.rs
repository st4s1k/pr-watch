use crate::controls::{sized, widest_face, Controls};
use crate::reader::settings::{
    job, JobSet, Settings, Source, Stage, JOBS, JOB_EFFORTS, JOB_SETTINGS,
};
use crate::reader::sources::{Pool, Step, Way};
use crate::run::cmd;
use crate::session::chain::Chain;
use crate::settings::{
    effort, head_name, model, model_key, picked_source, red_pick, row_name, source_models,
    source_pick, text_width,
};
use crate::sources::Sources;
use crate::tables::{inset, HEAD_HIGH};
use crate::Board;
use eframe::egui::{self, IdSalt, RichText, Ui};
use egui_extras::Column;
use prw_ui::tables::TableParts;
use prw_ui::theme::{self, regular, semibold, BODY, CONTROL_HIGH};

pub const JOBS_SOURCE: &str = "jobs source";

fn face_widths(ui: &Ui) -> Option<[f32; 3]> {
    let of =
        |f: &dyn Fn(&str) -> IdSalt| widest_face(ui.ctx(), JOB_SETTINGS.iter().map(|(k, ..)| f(k)));
    let sources = widest_face(
        ui.ctx(),
        JOBS.iter()
            .map(|(k, ..)| IdSalt::new(format!("source {k}"))),
    )?;
    let head = |face: f32, words: &str| {
        face.max(text_width(ui, words, regular(BODY)) + ui.spacing().button_padding.x)
    };
    Some([
        head(of(&|k| IdSalt::new(format!("{k} model")))?, "Model"),
        head(of(&|k| IdSalt::new(format!("{k} effort")))?, "Effort"),
        head(sources, "Source"),
    ])
}

fn name_width(ui: &Ui) -> f32 {
    JOB_SETTINGS
        .iter()
        .fold(text_width(ui, "Job", regular(BODY)), |most, (_, n, _)| {
            most.max(text_width(ui, n, semibold(BODY)))
        })
}

pub fn settings(ui: &mut Ui, b: &mut Board) {
    let t = theme::tokens(ui.ctx());
    let set = b.snap.settings.as_ref().clone();
    let room = ui.available_width();
    egui::ScrollArea::horizontal()
        .id_salt("jobs settings scroll")
        .show(ui, |ui| {
            ui.set_max_width(room);
            inset(ui, |ui| {
                let step = picked_source(b, &set, JOBS_SOURCE);
                if source_pick(ui, b, &set, JOBS_SOURCE, "", step) {
                    b.picks.retain(|id, _| {
                        !JOB_SETTINGS.iter().any(|(k, ..)| {
                            id == &format!("{k} model") || id == &format!("{k} effort")
                        })
                    });
                }
                let known = face_widths(ui);
                let faces = known.unwrap_or([0.0; 3]);
                let name = name_width(ui);
                TableParts::striped(ui, "jobs settings")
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
                        for (key, name_of, _) in JOB_SETTINGS {
                            let has_source = JOBS.iter().any(|(k, ..)| *k == key);
                            let row = row_step(&set, key, step);
                            body.row(CONTROL_HIGH, |mut row_ui| {
                                row_ui.col(|ui| {
                                    ui.label(row_name(ui, name_of));
                                });
                                row_ui.col(|ui| {
                                    sized(ui, faces[0], |ui| {
                                        job_pick(ui, b, &set, row, key, "model");
                                    });
                                });
                                row_ui.col(|ui| {
                                    sized(ui, faces[1], |ui| {
                                        job_pick(ui, b, &set, row, key, "effort");
                                    });
                                });
                                row_ui.col(|ui| {
                                    if has_source {
                                        sized(ui, faces[2], |ui| Sources::pick(ui, b, &set, key));
                                    } else {
                                        ui.add_space(ui.spacing().button_padding.x);
                                        ui.label(
                                            RichText::new(Sources::ORDER_LABEL).color(t.faint),
                                        );
                                    }
                                });
                                row_ui.col(|ui| match key {
                                    "docsweep" => {
                                        drop(ui.label(
                                            RichText::new("after each release").color(t.faint),
                                        ));
                                    }
                                    "groom" => {
                                        drop(ui.label(RichText::new("on news").color(t.faint)));
                                    }
                                    "dig" => {
                                        drop(ui.label(
                                            RichText::new("on a waiting topic").color(t.faint),
                                        ));
                                    }
                                    "docsfull" | "finder" | "optimizer" => {
                                        drop(ui.label(RichText::new("once a day").color(t.faint)));
                                    }
                                    "retry" => {
                                        drop(ui.label(RichText::new("on retry").color(t.faint)));
                                    }
                                    "queue-add" => {
                                        drop(
                                            ui.label(RichText::new("on queue-add").color(t.faint)),
                                        );
                                    }
                                    _ => drop(ui.label(RichText::new("on trouble").color(t.faint))),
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

pub fn row_step(s: &Settings, key: &str, picked: Step) -> Step {
    match job_of(s, key).source {
        Ok(Source::Subscription) => Step::Subscription,
        Ok(Source::Api) => Step::Api,
        Ok(Source::Antigravity) => {
            if matches!(picked, Step::Agy(..)) {
                picked
            } else {
                let first = s
                    .first_step(key, Chain::stage(key), "M", jiff::Timestamp::now())
                    .0;
                if matches!(first, Step::Agy(..)) {
                    first
                } else {
                    Step::Agy(Pool::Claude, Way::Subscription)
                }
            }
        }
        Ok(Source::Order) | Err(_) => picked,
    }
}

fn cell_of(s: &Settings, key: &str, step: Step) -> Stage {
    let j = job_of(s, key);
    j.cells.get(step.word()).cloned().unwrap_or_else(|| Stage {
        model: j.model.clone(),
        effort: j.effort.clone(),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Face {
    Pick { shown: String, options: Vec<String> },
    Red { why: String, options: Vec<String> },
    None,
}

pub const NO_EFFORT: &str = "This model takes no effort.";

pub fn model_face(s: &Settings, key: &str, step: Step) -> Face {
    let cell = cell_of(s, key, step);
    let pairs = source_models(s, step);
    let options: Vec<String> = pairs.iter().map(|(label, _)| label.clone()).collect();
    match &cell.model {
        Err(why) => Face::Red {
            why: why.clone(),
            options,
        },
        Ok(value) => {
            let shown = pairs.iter().find(|(_, own)| own == value).map_or_else(
                || {
                    if matches!(step, Step::Agy(..)) {
                        s.agy.name_of(value).unwrap_or(value).to_string()
                    } else {
                        model(s, value)
                    }
                },
                |(label, _)| label.clone(),
            );
            Face::Pick { shown, options }
        }
    }
}

pub fn model_value(s: &Settings, step: Step, label: &str) -> String {
    source_models(s, step)
        .into_iter()
        .find(|(own, _)| own == label)
        .map_or_else(
            || {
                if matches!(step, Step::Agy(..)) {
                    s.agy.value_of(label).unwrap_or(label).to_string()
                } else {
                    model_key(s, label)
                }
            },
            |(_, value)| value,
        )
}

pub fn effort_face(s: &Settings, key: &str, step: Step) -> Face {
    let cell = cell_of(s, key, step);
    let model = cell
        .model
        .as_deref()
        .ok()
        .filter(|_| matches!(step, Step::Agy(..)));
    let Some(efforts) = model.and_then(|m| s.agy.efforts_of(m)) else {
        let options = if matches!(step, Step::Agy(..)) {
            ["low", "medium", "high"].map(String::from).to_vec()
        } else {
            JOB_EFFORTS.map(String::from).to_vec()
        };
        return match &cell.effort {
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
    match &cell.effort {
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

pub fn fallback_hover(s: &Settings, step: Step) -> Option<String> {
    let why = s
        .agy
        .why_fallback
        .as_ref()
        .filter(|_| matches!(step, Step::Agy(..)))?;
    Some(format!(
        "Antigravity's list could not be read ({why}). This is the fallback list."
    ))
}

fn job_pick(ui: &mut Ui, b: &mut Board, s: &Settings, step: Step, key: &str, what: &str) {
    let id = format!("{key} {what}");
    let is_model = what == "model";
    let run = |label: &str| {
        cmd(&[
            "set-setting",
            key,
            step.word(),
            what,
            &if is_model {
                model_value(s, step, label)
            } else {
                label.to_string()
            },
        ])
    };
    let fallback = fallback_hover(s, step);
    match if is_model {
        model_face(s, key, step)
    } else {
        effort_face(s, key, step)
    } {
        Face::Pick { shown, options } => {
            Controls::pick(ui, b, &id, &shown, &options, fallback.as_deref(), run);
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
