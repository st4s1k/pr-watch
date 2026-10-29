// Runners' Settings, as one table (round 3: the same component for the same job): a row per runner, named by its
// lane, its plan and build models each over its effort and its source (dropdowns, one of several), its workflows (a
// switch); then the API credit and the cloud. Narrow enough for the top's left column (the maintainer, 2026-10-29,
// quiz "Two columns"): a model over its effort, not beside it, takes 424 pt where side by side took 650. Words as the
// terminal board's SessionSettings.tsx.
use crate::controls::{flip, pick, web_link};
use crate::read::text;
use crate::run::{cmd, Cmd};
use crate::runners::RUNNERS;
use crate::theme::{regular, semibold, SMALL, TEXT, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use serde_json::Value;

/// Each runner's row named by the lane it builds, in RUNNERS' order
const LANES: [&str; 5] = ["Features", "Bugs", "Tests", "Tools", "Rust"];

const SOURCES: [(&str, &str); 3] = [
    ("subscription", "Subscription"),
    ("api", "API credit"),
    ("cloud", "Cloud"),
];

pub fn settings(ui: &mut Ui, b: &mut Board) {
    let r = b.read.clone();
    egui::ScrollArea::horizontal()
        .id_salt("settings scroll")
        .show(ui, |ui| {
            TableBuilder::new(ui)
                .id_salt("settings")
                .vscroll(false)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::auto().at_least(60.0))
                .column(Column::auto())
                .column(Column::auto())
                .column(Column::remainder())
                .header(24.0, |mut h| {
                    for name in ["Runner", "Plan", "Build", "Source, workflows"] {
                        h.col(|ui| {
                            ui.label(RichText::new(name).font(semibold(SMALL)).color(TEXT3));
                        });
                    }
                })
                .body(|mut body| {
                    for ((key, _), lane) in RUNNERS.iter().zip(LANES) {
                        let s = r["settings"][key].clone();
                        body.row(58.0, |mut row| {
                            row.col(|ui| {
                                ui.label(RichText::new(lane).color(TEXT));
                            });
                            for part in ["plan", "build"] {
                                row.col(|ui| {
                                    let id = |what| format!("{} {part} {what}", owner(key));
                                    let (m, e) = (
                                        model(&r, text(&s[part], "model")),
                                        effort(text(&s[part], "effort")),
                                    );
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        let run = |what: &str, value: &str| {
                                            cmd(&["set-setting", owner(key), &format!("{part}.{what}"), value])
                                        };
                                        pick(ui, b, &id("model"), &m, &models(&r), |label| {
                                            run("model", &model_key(&r, label))
                                        });
                                        pick(ui, b, &id("effort"), &e, &EFFORTS.map(effort), |label| {
                                            run("effort", &effort_value(label))
                                        });
                                    });
                                });
                            }
                            // the source over the workflows' switch, as a model over its effort
                            row.col(|ui| {
                                let read = SOURCES
                                    .iter()
                                    .find(|(value, _)| *value == text(&s, "source"))
                                    .map_or("", |(_, words)| *words);
                                let id = format!("source {}", owner(key));
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    pick(ui, b, &id, read, &SOURCES.map(|(_, words)| words), |label| {
                                        let value = SOURCES.iter().find(|(_, w)| *w == label).map_or("", |s| s.0);
                                        cmd(&["set-setting", owner(key), "source", value])
                                    });
                                    ui.horizontal(|ui| {
                                        let on = s["workflows"].as_bool() == Some(true);
                                        let name = format!("workflows {}", owner(key));
                                        flip(ui, b, &name, on, |on| {
                                            cmd(&["set-setting", owner(key), "workflows", if on { "true" } else { "false" }])
                                        });
                                        ui.label(
                                            RichText::new("Workflows")
                                                .font(regular(SMALL))
                                                .color(TEXT3),
                                        );
                                    });
                                });
                            });
                        });
                    }
                });
        });
    ui.add_space(6.0);
    // each switch on a line of its own with its words: a wrapped row parted Cloud from its Usage link
    ui.horizontal(|ui| {
        ui.label(RichText::new("API credit").color(TEXT2));
        flip(ui, b, "API credit", r["api_credit"].as_bool() == Some(true), |on| on_off("api-credit", on));
        let used_up = text(&r["credit"], "used_up");
        ui.label(
            RichText::new(format!("Used up at {used_up}"))
                .font(regular(SMALL))
                .color(TEXT3),
        );
        web_link(ui, "Billing", "https://platform.claude.com/settings/billing");
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("Cloud").color(TEXT2));
        flip(ui, b, "cloud", r["cloud_on"].as_bool() == Some(true), |on| on_off("cloud", on));
        web_link(ui, "Usage", "https://claude.ai/settings/usage");
    });
}

/// `api-credit on|off`, `cloud on|off`
fn on_off(what: &str, on: bool) -> Cmd {
    cmd(&[what, if on { "on" } else { "off" }])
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
fn owner(key: &str) -> &str {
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
