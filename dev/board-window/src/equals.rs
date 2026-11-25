// The Equal levels table on the Sources card (specs/session-settings.md; the maintainer, 2026-11-21: "we need another table
// in sources that maps capabilities from one source model and effort to another source model and effort"): each row maps one
// model and effort to another, separated by "=", with a remove button and an Add level button under the table. Presses run
// `set-order equal` (cmds/setorder.rs).
use crate::controls::{sized, Controls, Kind};
use crate::icons::Icon;
use crate::reader::settings::{Settings, SIZE_EFFORTS};
use crate::run::cmd;
use crate::settings::{head_name, model, model_key};
use crate::tables::{head_cell, Table, HEAD_HIGH};
use crate::theme::{self, regular, semibold, BODY, CONTROL_HIGH, TEXT2, TEXT3};
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{self, RichText, Ui};
use egui_extras::Column;

const CLAUDE_ALIASES: [&str; 4] = ["opus", "fable", "sonnet", "haiku"];
const DEFAULT_TO_MODEL: &str = "gemini-4-neon";
const DEFAULT_TO_EFFORT: &str = "low";
const CHEVRON_WIDE: f32 = 20.0;
const EQ_WIDE: f32 = 16.0;
const REMOVE_WIDE: f32 = CONTROL_HIGH;
const ADD_GAP: f32 = 4.0;
const GAP_COUNT: f32 = 6.0;

/// Column widths for the Equal levels table
struct EqualCols {
    model: f32,
    effort: f32,
    min_wide: f32,
}

/// The editable Equal levels table on the Sources card
pub struct EqualTable;

impl EqualTable {
    /// Model options for dropdowns: Claude aliases and non-excluded Antigravity models
    fn model_options(s: &Settings) -> Vec<String> {
        let mut out: Vec<String> = CLAUDE_ALIASES.iter().map(|alias| model(s, alias)).collect();
        for name in s.agy.names_without(s.orders.excluded_of("antigravity")) {
            if !out.contains(&name) {
                out.push(name);
            }
        }
        out
    }

    /// Display label for a stored model id or Claude alias
    fn model_face(s: &Settings, model_id: &str) -> String {
        s.agy
            .name_of(model_id)
            .map_or_else(|| model(s, model_id), String::from)
    }

    /// Stored value for a picked model label
    fn model_value(s: &Settings, label: &str) -> String {
        s.agy
            .value_of(label)
            .map_or_else(|| model_key(s, label), String::from)
    }

    /// Effort options for `model_id`: agy's listed efforts when non-empty, else `SIZE_EFFORTS`
    fn effort_options(s: &Settings, model_id: &str) -> Vec<String> {
        match s.agy.efforts_of(model_id) {
            Some(efforts) if !efforts.is_empty() => efforts.to_vec(),
            _ => SIZE_EFFORTS.iter().map(|e| (*e).to_string()).collect(),
        }
    }

    /// Column widths so every dropdown face fits its widest option and stored value
    fn widths(ui: &Ui, s: &Settings, models: &[String]) -> EqualCols {
        let pad = ui.spacing().button_padding.x * 2.0 + CHEVRON_WIDE;
        let text = |w: &str| Widths::text(ui.ctx(), w, regular(BODY)) + pad;
        let stored_models = s.orders.equal.iter().flat_map(|r| {
            [
                Self::model_face(s, &r.from.model),
                Self::model_face(s, &r.to.model),
            ]
        });
        let head = Widths::text(ui.ctx(), "Equal levels", semibold(BODY)).max(text("Model"));
        let model_wide = models
            .iter()
            .cloned()
            .chain(stored_models)
            .map(|n| text(&n))
            .fold(head, f32::max);
        let stored_efforts = s
            .orders
            .equal
            .iter()
            .flat_map(|r| [r.from.effort.as_str(), r.to.effort.as_str()]);
        let effort_wide = SIZE_EFFORTS
            .into_iter()
            .chain(stored_efforts)
            .map(text)
            .fold(text("Effort"), f32::max);
        let min_wide =
            model_wide * 2.0 + effort_wide * 2.0 + EQ_WIDE + REMOVE_WIDE + theme::GAP.x * GAP_COUNT;
        EqualCols {
            model: model_wide,
            effort: effort_wide,
            min_wide,
        }
    }

    /// Draws the Equal levels striped table inside a horizontal scroll area, with Add level under it
    pub fn draw(ui: &mut Ui, b: &mut Board, s: &Settings) {
        let models = Self::model_options(s);
        let cols = Self::widths(ui, s, &models);
        let room = ui.available_width();
        egui::ScrollArea::horizontal()
            .id_salt("equal levels scroll")
            .show(ui, |ui| {
                ui.set_max_width(room.max(cols.min_wide));
                Self::table(ui, b, s, &cols, &models);
            });
        ui.add_space(ADD_GAP);
        let from = s.orders.free_level(); // a new row never repeats a pair another row names
        Controls::action(
            ui,
            b,
            Icon::Plus,
            "Add level",
            "",
            Kind::Plain,
            cmd(&[
                "set-order",
                "equal",
                "add",
                &from.model,
                &from.effort,
                DEFAULT_TO_MODEL,
                DEFAULT_TO_EFFORT,
            ]),
        );
    }

    /// Draws the striped table rows of equal model and effort pairs
    fn table(ui: &mut Ui, b: &mut Board, s: &Settings, cols: &EqualCols, models: &[String]) {
        Table::striped(ui, "equal levels")
            .column(Column::exact(cols.model))
            .column(Column::exact(cols.effort))
            .column(Column::exact(EQ_WIDE))
            .column(Column::exact(cols.model))
            .column(Column::exact(cols.effort))
            .column(Column::exact(REMOVE_WIDE))
            .column(Column::remainder().clip(true))
            .header(HEAD_HIGH, |mut h| {
                h.col(|ui| {
                    head_cell(ui);
                    ui.label(
                        RichText::new("Equal levels")
                            .font(semibold(BODY))
                            .color(TEXT2),
                    );
                });
                h.col(|ui| head_name(ui, "Effort", true));
                h.col(|ui| head_cell(ui));
                h.col(|ui| head_name(ui, "Model", true));
                h.col(|ui| head_name(ui, "Effort", true));
                h.col(|ui| head_cell(ui));
                h.col(|ui| head_cell(ui));
            })
            .body(|mut body| {
                for (i, row) in s.orders.equal.iter().enumerate() {
                    let n = (i + 1).to_string();
                    let from_face = Self::model_face(s, &row.from.model);
                    let to_face = Self::model_face(s, &row.to.model);
                    let from_efforts = Self::effort_options(s, &row.from.model);
                    let to_efforts = Self::effort_options(s, &row.to.model);
                    body.row(CONTROL_HIGH, |mut r| {
                        r.col(|ui| {
                            let name = format!("Equal level {n} from model");
                            if let Some(o) = sized(ui, cols.model, |ui| {
                                Controls::dropdown(ui, &name, &from_face, models, &[])
                            }) {
                                b.press(
                                    format!("{name}: {o}"),
                                    cmd(&[
                                        "set-order",
                                        "equal",
                                        "set",
                                        &n,
                                        "from-model",
                                        &Self::model_value(s, &o),
                                    ]),
                                );
                            }
                        });
                        r.col(|ui| {
                            let name = format!("Equal level {n} from effort");
                            if let Some(o) = sized(ui, cols.effort, |ui| {
                                Controls::dropdown(ui, &name, &row.from.effort, &from_efforts, &[])
                            }) {
                                b.press(
                                    format!("{name}: {o}"),
                                    cmd(&["set-order", "equal", "set", &n, "from-effort", &o]),
                                );
                            }
                        });
                        r.col(|ui| {
                            ui.label(RichText::new("=").color(TEXT3));
                        });
                        r.col(|ui| {
                            let name = format!("Equal level {n} to model");
                            if let Some(o) = sized(ui, cols.model, |ui| {
                                Controls::dropdown(ui, &name, &to_face, models, &[])
                            }) {
                                b.press(
                                    format!("{name}: {o}"),
                                    cmd(&[
                                        "set-order",
                                        "equal",
                                        "set",
                                        &n,
                                        "to-model",
                                        &Self::model_value(s, &o),
                                    ]),
                                );
                            }
                        });
                        r.col(|ui| {
                            let name = format!("Equal level {n} to effort");
                            if let Some(o) = sized(ui, cols.effort, |ui| {
                                Controls::dropdown(ui, &name, &row.to.effort, &to_efforts, &[])
                            }) {
                                b.press(
                                    format!("{name}: {o}"),
                                    cmd(&["set-order", "equal", "set", &n, "to-effort", &o]),
                                );
                            }
                        });
                        r.col(|ui| {
                            Controls::quiet(
                                ui,
                                b,
                                Icon::Close,
                                "Remove equal level",
                                &n,
                                true,
                                cmd(&["set-order", "equal", "remove", &n]),
                            );
                        });
                        r.col(|_| {});
                    });
                }
            });
    }
}
