// The Plan order and the Build order on the Sources card (specs/session-settings.md; the maintainer, 2026-11-06: "I want to
// be able to configure in settings what I want for plan and for build"): a table each, one row a step. A step has a Source,
// a Model (Antigravity steps only) and Move up, Move down and Remove; "Add step" under each table. A press runs `set-order`
// (cmds/setorder.rs). Rows on Order follow these; a source that is used up or off is skipped, never switched off.
use crate::controls::{sized, Controls};
use crate::icons::Icon;
use crate::reader::settings::Settings;
use crate::reader::sources::Step;
use crate::run::cmd;
use crate::settings::head_name;
use crate::sources::Sources;
use crate::tables::{head_cell, inset, Table, HEAD_HIGH};
use crate::theme::{self, regular, semibold, BODY, CONTROL_HIGH, RED, TEXT2, TEXT3};
use crate::widths::Widths;
use crate::Board;
use eframe::egui::{Label, RichText, Ui};
use egui_extras::Column;

const SOURCES: [&str; 3] = ["API credit", "Antigravity", "Subscription"];
const WORDS: [&str; 3] = ["api", "antigravity", "subscription"];
const CLAUDE: &str = "Row's Claude"; // the model "claude" is: the row's own
const NOT_LISTED: &str = "agy does not list this model, so it is skipped";
const STEP_WIDE: f32 = 34.0;
const ICON_GAP: f32 = 4.0;
const ACTIONS_WIDE: f32 = CONTROL_HIGH * 3.0 + ICON_GAP * 2.0;
const TABLE_GAP: f32 = 10.0;
const FOOT_GAP: f32 = 4.0;
const CHEVRON_WIDE: f32 = 20.0;

/// Column widths shared by the Plan and Build tables so their columns stand on one x
struct Cols {
    source: f32,
    model: f32,
}

/// The editable Plan and Build order tables on the Sources card
pub struct OrdersTable;

impl OrdersTable {
    /// The word a source's name stands for
    fn word_of(name: &str) -> &'static str {
        SOURCES.iter().position(|s| *s == name).map_or(WORDS[2], |at| WORDS[at])
    }

    /// The Plan table, the Build table and the line under them; a file that cannot be read shows its reason first, and the
    /// tables then hold the defaults, which is what the runners use
    pub fn draw(ui: &mut Ui, b: &mut Board, s: &Settings) {
        if let Some(why) = &s.orders_unread {
            Sources::red_note(ui, why);
        }
        let options = Self::model_options(s);
        let cols = Self::widths(ui, s, &options);
        inset(ui, |ui| {
            ui.spacing_mut().item_spacing = theme::GAP;
            Self::table(ui, b, s, "plan", &cols, &options);
            ui.add_space(TABLE_GAP);
            Self::table(ui, b, s, "build", &cols, &options);
        });
        ui.add_space(FOOT_GAP);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(FOOT_GAP);
            ui.add(Label::new(RichText::new("Rows on Order follow this. A source that is used up or off is skipped.").color(TEXT3)).wrap());
        });
    }

    /// The Model dropdown's options: the row's Claude, then every model agy lists
    fn model_options(s: &Settings) -> Vec<String> {
        std::iter::once(CLAUDE.to_string()).chain(s.agy.names()).collect()
    }

    /// The widths of the Source and Model columns, one for both tables so their columns stand on one x
    fn widths(ui: &Ui, s: &Settings, models: &[String]) -> Cols {
        let pad = ui.spacing().button_padding.x * 2.0 + CHEVRON_WIDE; // the face's padding and chevron
        let text = |w: &str| Widths::text(ui.ctx(), w, regular(BODY)) + pad;
        let source = SOURCES.iter().map(|w| text(w)).fold(text("Source"), f32::max);
        let stored = s.orders.plan.iter().chain(&s.orders.build).filter_map(|step| match step {
            Step::Agy(m) => Some(Self::model_face(s, m)),
            _ => None,
        });
        let model = models.iter().cloned().chain(stored).map(|n| text(&n)).fold(text("Model").max(text("Row's own")), f32::max);
        Cols { source, model }
    }

    /// A step's model face: "Row's Claude", the name agy shows, else the value as stored (red when the step is skipped)
    fn model_face(s: &Settings, model: &str) -> String {
        match s.agy.name_of(model) {
            _ if model == "claude" => CLAUDE.to_string(),
            Some(name) => name.to_string(),
            None => model.to_string(),
        }
    }

    fn table(ui: &mut Ui, b: &mut Board, s: &Settings, stage: &str, cols: &Cols, models: &[String]) {
        let title = if stage == "plan" { "Plan" } else { "Build" };
        let steps = s.orders.of(stage);
        let sub_at = steps.iter().position(|step| *step == Step::Subscription);
        let id = |what: &str, i: usize| format!("{title} step {} {what}", i + 1);
        Table::striped(ui, ("order", stage))
            .column(Column::exact(STEP_WIDE))
            .column(Column::exact(cols.source))
            .column(Column::exact(cols.model))
            .column(Column::exact(ACTIONS_WIDE))
            .column(Column::remainder().clip(true))
            .header(HEAD_HIGH, |mut h| {
                h.col(|ui| {
                    head_cell(ui);
                    ui.label(RichText::new(title).font(semibold(BODY)).color(TEXT2));
                });
                for (i, n) in ["Source", "Model", "", ""].into_iter().enumerate() {
                    h.col(|ui| head_name(ui, n, i < 2));
                }
            })
            .body(|mut body| {
                for (i, step) in steps.iter().enumerate() {
                    let n = (i + 1).to_string();
                    body.row(CONTROL_HIGH, |mut row| {
                        row.col(|ui| {
                            ui.label(RichText::new(&n).color(TEXT3));
                        });
                        row.col(|ui| {
                            let read = SOURCES[WORDS.iter().position(|w| *w == step.source()).unwrap_or(2)];
                            let name = id("source", i);
                            if let Some(o) = sized(ui, cols.source, |ui| Controls::dropdown(ui, &name, read, &SOURCES, &[])) {
                                b.press(format!("{name}: {o}"), cmd(&["set-order", stage, "source", &n, Self::word_of(&o)]));
                            }
                        });
                        row.col(|ui| match step {
                            Step::Agy(model) => {
                                let face = Self::model_face(s, model);
                                let red = !step.listed(&s.agy);
                                let name = id("model", i);
                                let shown = ui.scope(|ui| {
                                    if red {
                                        ui.visuals_mut().override_text_color = Some(RED);
                                    }
                                    sized(ui, cols.model, |ui| Controls::dropdown(ui, &name, &face, models, &[]))
                                });
                                let picked = shown.inner;
                                if red {
                                    shown.response.on_hover_text(NOT_LISTED);
                                }
                                if let Some(o) = picked {
                                    let value = if o == CLAUDE { "claude" } else { s.agy.value_of(&o).unwrap_or(&o) };
                                    b.press(format!("{name}: {o}"), cmd(&["set-order", stage, "model", &n, value]));
                                }
                            }
                            _ => {
                                ui.add_space(ui.spacing().button_padding.x);
                                ui.label(RichText::new("Row's own").color(TEXT3));
                            }
                        });
                        row.col(|ui| {
                            ui.spacing_mut().item_spacing.x = ICON_GAP;
                            let o = format!("{title} {n}");
                            let first = (i == 0).then_some("It is the first step.");
                            let last = (i + 1 == steps.len()).then_some("It is the last step.");
                            Controls::quiet_why(ui, b, Icon::Up, "Move up", &o, first, cmd(&["set-order", stage, "up", &n]));
                            Controls::quiet_why(ui, b, Icon::Down, "Move down", &o, last, cmd(&["set-order", stage, "down", &n]));
                            Controls::quiet(ui, b, Icon::Close, "Remove step", &o, true, cmd(&["set-order", stage, "remove", &n]));
                        });
                        row.col(|ui| {
                            if sub_at.is_some_and(|at| i > at) {
                                ui.label(RichText::new("Never tried").color(TEXT3))
                                    .on_hover_text("Subscription is always last, so steps after it are never tried.");
                            }
                        });
                    });
                }
                body.row(CONTROL_HIGH, |mut row| {
                    row.col(|_| {});
                    row.col(|ui| {
                        let name = format!("{title} add step");
                        if let Some(o) = sized(ui, cols.source, |ui| Controls::dropdown(ui, &name, "Add step", &SOURCES, &[])) {
                            b.press(format!("{name}: {o}"), cmd(&["set-order", stage, "add", Self::word_of(&o)]));
                        }
                    });
                    row.col(|_| {});
                    row.col(|_| {});
                    row.col(|_| {});
                });
            });
    }
}
