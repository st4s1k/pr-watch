mod charts;
mod plot;
mod usage;

use super::choices::Choices;
use crate::kit::{Fixture, Part, PartKind, PartState, PartStates, Setting, StateEntry};
use crate::parts::{self, Fact};
use crate::tables::TableParts;
use crate::theme::{self, Tone};
use egui::{RichText, Ui};
use egui_extras::Column;

use charts::{ChartPickPart, DayChartPart, FiveHourChartPart, WeekChartPart};
use plot::{AreaUnderPart, LegendPart, SwatchMarkPart};
use usage::{FiguresPart, GateControlsPart, UsagePanelPart};

pub(crate) fn all() -> Vec<Box<dyn Part>> {
    vec![
        Box::new(TablePartsEntry),
        Box::new(FactsPart),
        Box::new(FactsGridPart),
        Box::new(FiguresPart),
        Box::new(ChartPickPart),
        Box::new(WeekChartPart),
        Box::new(DayChartPart),
        Box::new(FiveHourChartPart),
        Box::new(GateControlsPart),
        Box::new(UsagePanelPart),
        Box::new(LegendPart),
        Box::new(SwatchMarkPart),
        Box::new(AreaUnderPart),
        Box::new(LogBoxPart),
    ]
}

pub struct TablePartsEntry;

impl Part for TablePartsEntry {
    fn id(&self) -> &'static str {
        "table-parts"
    }

    fn title(&self) -> &'static str {
        "Table parts"
    }

    fn kind(&self) -> PartKind {
        PartKind::Row
    }

    fn note(&self) -> &'static str {
        "Striped egui_extras table helpers: column header strip, inset frame, row tint, and 2 pt left accent bar."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("title", "Fix flaky test", "Title in the first table row."),
            Setting::text("status", "Ready", "Status in the second column."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks(
                "None. Table rows show busy work through a pill or spinner inside a cell.",
            ),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let hovered = theme::forced_hover(ui.ctx());
        let title = fixture.text("title").to_string();
        let status = fixture.text("status").to_string();
        let key = format!("kit-table-{state:?}");
        TableParts::inset(ui, |ui| {
            TableParts::builder(ui, &key)
                .column(Column::exact(theme::KIT_TABLE_COL))
                .column(Column::exact(theme::KIT_TABLE_COL))
                .header(TableParts::HEAD_HIGH, |mut header| {
                    header.col(|ui| {
                        TableParts::head_cell(ui);
                        ui.add_space(TableParts::bar_gap(ui));
                        ui.label(RichText::new("Item").color(t.muted));
                    });
                    header.col(|ui| {
                        TableParts::head_cell(ui);
                        ui.label(RichText::new("State").color(t.muted));
                    });
                })
                .body(|mut body| {
                    body.row(TableParts::ROW_HIGH, |mut row| {
                        row.set_hovered(hovered);
                        row.col(|ui| {
                            if state == PartState::Error {
                                TableParts::row_tint(ui, t.red_wash);
                                TableParts::row_bar(ui, t.red);
                            } else {
                                TableParts::row_bar(ui, t.green);
                            }
                            ui.add_space(TableParts::bar_gap(ui));
                            ui.label(&title);
                        });
                        row.col(|ui| {
                            if state == PartState::Error {
                                TableParts::row_tint(ui, t.red_wash);
                            }
                            ui.label(RichText::new(&status).color(if state == PartState::Error {
                                t.red
                            } else {
                                t.muted
                            }));
                        });
                    });
                });
        });
    }
}

pub struct FactsPart;

impl Part for FactsPart {
    fn id(&self) -> &'static str {
        "facts"
    }

    fn title(&self) -> &'static str {
        "Facts row"
    }

    fn kind(&self) -> PartKind {
        PartKind::Row
    }

    fn note(&self) -> &'static str {
        "Inline number-and-label facts separated by space; zero values recede in dim ink."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["cut-text"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("count", "4", "Leading number; zero turns dim."),
            Setting::text("what", "waiting", "Words after the number."),
            Setting::choice("tone", 3, Choices::TONES, "Colour tone for the number."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. Facts are read-only text with no hover fill."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. Facts show counts and have no busy spinner."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let count = fixture.text("count").to_string();
        let what = fixture.text("what").to_string();
        let tone = if state == PartState::Error {
            Tone::Red
        } else {
            Choices::tone(fixture.choice("tone"))
        };
        let all = [
            Fact {
                value: count,
                what,
                tone,
                lit: state == PartState::Error,
            },
            parts::fact(0, "failed", Tone::Red),
        ];
        ui.horizontal(|ui| parts::facts(ui, &all));
    }
}

pub struct FactsGridPart;

impl Part for FactsGridPart {
    fn id(&self) -> &'static str {
        "facts-grid"
    }

    fn title(&self) -> &'static str {
        "Facts grid"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "Unstriped two-column label and value grid whose rows match control height."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("label", "Branch", "Row label on the left."),
            Setting::text("value", "main", "Row value on the right."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. A facts grid is static layout with no hover fill."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A facts grid lays out rows and has no busy state."),
            error: StateEntry::Lacks(
                "None. Errors belong to individual values inside the grid, not the grid itself.",
            ),
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let label = fixture.text("label").to_string();
        let value = fixture.text("value").to_string();
        let id = format!("kit-facts-grid-{state:?}");
        parts::grid(ui, &id, 2, |ui| {
            parts::row(ui, &label, |ui| {
                ui.label(&value);
            });
        });
    }
}

pub struct LogBoxPart;

impl Part for LogBoxPart {
    fn id(&self) -> &'static str {
        "log-box"
    }

    fn title(&self) -> &'static str {
        "Log box"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "Scrollable monospace log area with a drag handle below it."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text(
            "line",
            "2026-12-07 09:00 ready",
            "Sample log line.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A log box shows lines without a spinner."),
            error: StateEntry::Lacks("None. Errors appear in log text, not a box style."),
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let sample = fixture.text("line").to_string();
        let lines = vec![sample.clone(), format!("{sample} (2)")];
        let mut height = 96.0;
        let key = format!("kit-log-{state:?}");
        parts::log_box(ui, &key, &lines, &mut height, true, false);
    }
}
