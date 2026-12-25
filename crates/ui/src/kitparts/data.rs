use super::choices::Choices;
use crate::area::Area;
use crate::daychart::{DayChart, DayHour, DayPlot, DayTotals};
use crate::fivehourchart::{FiveHourChart, FiveHourPlot};
use crate::gatecontrols::{GateControls, GateSpec, GateUnit};
use crate::kit::{
    Fixture, Part, PartKind, PartState, PartStates, Setting, SettingValue, StateEntry,
};
use crate::parts::{self, Fact};
use crate::tables::TableParts;
use crate::theme::{self, Tone};
use crate::usage::{self, Figure, FigurePill, Swatch};
use crate::usagepanel::{
    week_legend, FollowControl, FollowToggle, ModePicker, OtherSourceRow, UsageChartView,
    UsagePanel, WeekLegendLabels,
};
use crate::weekchart::{AxisTag, RunOut, WeekChart, WeekPlot};
use egui::{RichText, Ui};
use egui_extras::Column;
use egui_plot::Plot;

const RESET_HM: &str = "14:00";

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

pub struct FiguresPart;

impl Part for FiguresPart {
    fn id(&self) -> &'static str {
        "figures"
    }

    fn title(&self) -> &'static str {
        "Usage figures"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "Adaptive Usage figures that lay out in one row when wide and stack when narrow."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["facts-grid", "pill"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("name", "This week", "Heading above the figure."),
            Setting::text("value", "64 %", "Primary value text."),
            Setting::text("note", "Resets Mon 07:00", "Muted note below the value."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. Figures are read-only numbers with no hover fill."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. Figures display snapshots and have no spinner."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let name = fixture.text("name").to_string();
        let value = fixture.text("value").to_string();
        let note = fixture.text("note").to_string();
        let tone = if state == PartState::Error {
            Tone::Red
        } else {
            Tone::Plain
        };
        let all = [Figure {
            name,
            value,
            tone,
            pills: vec![FigurePill {
                words: if state == PartState::Error {
                    "Over pace".into()
                } else {
                    "+2 % ahead".into()
                },
                tone: if state == PartState::Error {
                    Tone::Red
                } else {
                    Tone::Amber
                },
                hover: String::new(),
            }],
            note,
        }];
        usage::figures(ui, &all);
    }
}

pub struct WeekChartPart;

impl Part for WeekChartPart {
    fn id(&self) -> &'static str {
        "week-chart"
    }

    fn title(&self) -> &'static str {
        "Week chart"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "Weekly usage plot with pace line, staircase, limits, hover crosshair, and axis tags."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["area-under"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::number("used", 62.0, "Current weekly usage percentage."),
            Setting::bool("run_out", false, "Shows the red run-out marker."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks(
                "None. The chart tracks pointer coordinates live rather than a fixed hover fill.",
            ),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. The week chart draws completed series only."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let used_pct = f64::from(fixture.number("used").clamp(0.0, 100.0));
        let show_run_out = state == PartState::Error || fixture.bool("run_out");
        let id = match state {
            PartState::Normal => "kit-week-normal",
            PartState::Hover => "kit-week-hover",
            PartState::Disabled => "kit-week-disabled",
            PartState::Busy => "kit-week-busy",
            PartState::Error => "kit-week-error",
        };
        let plot = WeekPlot {
            id,
            top: 104.0,
            week_colour: if show_run_out { t.red } else { t.green },
            day_marks: vec![(0.0, "Mon"), (50.0, "Thu"), (100.0, "Mon")],
            lit_day: None,
            staircase: vec![[0.0, 15.0], [50.0, 55.0], [100.0, 100.0]],
            daily_ladder: vec![],
            week_line: vec![],
            quiet_from: Some(92.0),
            pause_line: vec![],
            go_on_line: vec![],
            spend: None,
            ring: None,
            extra: vec![],
            extra_label: None,
            allowed: None,
            prwatch: vec![[0.0, 0.0], [50.0, used_pct * 0.4]],
            builds: vec![[0.0, 0.0], [50.0, used_pct * 0.6]],
            used: vec![[0.0, 0.0], [50.0, used_pct]],
            ahead: vec![[50.0, used_pct], [100.0, (used_pct * 1.4).min(104.0)]],
            run_out: show_run_out.then(|| RunOut {
                x: 82.0,
                label: "Sun 18:00".into(),
            }),
            five_h_limit: None,
            lit_line: None,
            tags: vec![AxisTag {
                words: format!("{used_pct:.0} %"),
                colour: if show_run_out { t.red } else { t.green },
                y: used_pct,
            }],
        };
        let width = ui.available_width().min(theme::KIT_PLOT_WIDTH);
        ui.set_max_width(width);
        let _ = WeekChart::show(ui, &plot);
    }
}

pub struct LegendPart;

impl Part for LegendPart {
    fn id(&self) -> &'static str {
        "legend"
    }

    fn title(&self) -> &'static str {
        "Legend"
    }

    fn kind(&self) -> PartKind {
        PartKind::Bar
    }

    fn note(&self) -> &'static str {
        "Wrapping row of chart legend swatches paired with muted labels."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["swatch"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::text("first", "Used", "Label for the solid series swatch."),
            Setting::text("second", "Pace", "Label for the dashed series swatch."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. Legend items have no hover background."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A legend describes static series."),
            error: StateEntry::Lacks("None. A legend carries no error state."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let first = fixture.text("first").to_string();
        let second = fixture.text("second").to_string();
        let all = [
            Swatch::line(first, t.green),
            Swatch::dashed(second, t.muted),
        ];
        ui.horizontal_wrapped(|ui| usage::legend(ui, &all));
    }
}

pub struct SwatchMarkPart;

impl Part for SwatchMarkPart {
    fn id(&self) -> &'static str {
        "swatch"
    }

    fn title(&self) -> &'static str {
        "Swatch"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Legend line, dashed line, dotted line, stepped line, band square, or ring mark."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::choice("kind", 0, Choices::SWATCH_KINDS, "Swatch mark pattern."),
            Setting::choice("tone", 2, Choices::TONES, "Swatch colour token."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. A swatch mark is decorative and non-interactive."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. A swatch mark is static."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let colour = if state == PartState::Error {
            t.red
        } else {
            Choices::tone(fixture.choice("tone")).colour(t)
        };
        let swatch = match fixture.choice("kind") {
            "Dashed" => Swatch::dashed("Series", colour),
            "Dotted" => Swatch::dotted("Series", colour),
            "Stepped" => Swatch::stepped("Series", colour),
            "Band" => Swatch::band("Series", colour),
            "Ring" => Swatch::ring("Series", colour),
            _ => Swatch::line("Series", colour),
        };
        usage::swatch(ui, &swatch);
    }
}

pub struct AreaUnderPart;

impl Part for AreaUnderPart {
    fn id(&self) -> &'static str {
        "area-under"
    }

    fn title(&self) -> &'static str {
        "Area under line"
    }

    fn kind(&self) -> PartKind {
        PartKind::Other
    }

    fn note(&self) -> &'static str {
        "Translucent filled area drawn under a chart series or between two lines inside an egui_plot canvas."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::number("peak", 70.0, "Peak height of the sample series."),
            Setting::bool(
                "between",
                false,
                "Fills between two series instead of down to zero.",
            ),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks("None. Filled plot area disables hover interaction."),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. Filled plot area draws completed data."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let peak = f64::from(fixture.number("peak").clamp(10.0, 100.0));
        let between = fixture.bool("between");
        let colour = if state == PartState::Error {
            t.red
        } else {
            t.green
        };
        let id = format!("kit-area-{state:?}");
        let width = ui.available_width().min(theme::KIT_PLOT_WIDTH);
        Plot::new(id)
            .width(width)
            .height(theme::KIT_PLOT_HEIGHT)
            .show_axes(false)
            .show_grid(false)
            .allow_drag(false)
            .allow_zoom(false)
            .allow_scroll(false)
            .show(ui, |p| {
                let pts = [[0.0, 10.0], [50.0, peak], [100.0, peak * 0.8]];
                if between {
                    let low = [[0.0, 4.0], [50.0, peak * 0.4], [100.0, peak * 0.3]];
                    Area::between(p, &low, &pts, colour, 0.25);
                } else {
                    Area::under(p, &pts, 0.0, colour, 0.25);
                }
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

pub struct ChartPickPart;

impl Part for ChartPickPart {
    fn id(&self) -> &'static str {
        "chart-pick"
    }

    fn title(&self) -> &'static str {
        "Chart view switcher"
    }

    fn kind(&self) -> PartKind {
        PartKind::Bar
    }

    fn note(&self) -> &'static str {
        "Segmented Week | Day | 5h switcher."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::bool("has_5h", true, "Include the 5h segment.")]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. View switching is instant and has no spinner."),
            error: StateEntry::Lacks("None. View switching carries no error state."),
        }
    }

    fn draw(&self, ui: &mut Ui, _state: PartState, fixture: &mut Fixture) {
        let _ = usage::chart_pick(ui, "Week", fixture.bool("has_5h"));
    }
}

pub struct DayChartPart;

impl Part for DayChartPart {
    fn id(&self) -> &'static str {
        "day-chart"
    }

    fn places(&self) -> &'static [&'static str] {
        &["Usage"]
    }

    fn title(&self) -> &'static str {
        "Day chart"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "Single-day usage plot with stacked caller bands, hourly bars, and day breakdown."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["area-under"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::text("title", "Wed 4", "Heading for the day.")]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks(
                "None. The day chart tracks pointer coordinates live rather than a fixed hover fill.",
            ),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. The day chart draws completed snapshots only."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let id = match state {
            PartState::Normal => "kit-day-normal",
            PartState::Hover => "kit-day-hover",
            PartState::Disabled => "kit-day-disabled",
            PartState::Busy => "kit-day-busy",
            PartState::Error => "kit-day-error",
        };
        let title = fixture.text("title").to_string();
        let hours = [DayHour {
            hour: 9,
            total: 2.0,
            builds: 0.0,
            prwatch: 0.8,
            sessions: 1.2,
        }];
        let plot = DayPlot {
            id,
            title: &title,
            prev: Some("Tue"),
            next: Some("Thu"),
            start_hour: 0,
            start_min: 0,
            end_day: "Thu",
            end_hour: 0,
            end_min: 0,
            from: 28.5,
            to: 42.8,
            base: 0.0,
            floor: 8.0,
            high: 26.0,
            week_colour: if state == PartState::Error {
                t.red
            } else {
                t.green
            },
            used: &[[28.5, 10.0], [36.0, 14.0], [42.8, 18.0]],
            builds: &[],
            prwatch: &[[28.5, 4.0], [36.0, 5.5], [42.8, 7.0]],
            calendar: &[[28.5, 28.5], [42.8, 42.8]],
            allowed: &[[28.5, 10.0], [42.8, 25.0]],
            pause: &[[28.5, 20.0], [42.8, 22.0]],
            go_on: &[],
            steps: &[],
            steps_name: "Workdays",
            zig: &[],
            extra: &[],
            extra_label: None,
            cross: None,
            room: None,
            hours: &hours,
            totals: Some(DayTotals {
                total: 8.0,
                prwatch: 3.0,
                sessions: 5.0,
                max_total: 2.0,
                max_prwatch: 0.8,
                max_sessions: 1.2,
            }),
            active_5h: None,
            five_h_ladder: &[],
            five_h_label: None,
            lit_line: None,
            show_gate_legend: true,
            note: "The week allowed 15.0 % that day.",
        };
        let width = ui.available_width().min(theme::KIT_PLOT_WIDTH);
        ui.set_max_width(width);
        let _ = DayChart::show(ui, &plot);
    }
}

pub struct FiveHourChartPart;

impl Part for FiveHourChartPart {
    fn id(&self) -> &'static str {
        "five-hour-chart"
    }

    fn places(&self) -> &'static [&'static str] {
        &["Usage"]
    }

    fn title(&self) -> &'static str {
        "5-hour chart"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "Five-hour window curve with pace line and stacked caller split."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &["area-under"]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::number(
            "used",
            48.0,
            "Current 5h usage percentage.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks(
                "None. The 5h chart tracks pointer coordinates live rather than a fixed hover fill.",
            ),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. The 5h chart draws completed snapshots only."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let used = f64::from(fixture.number("used").clamp(0.0, 100.0));
        let id = match state {
            PartState::Normal => "kit-5h-normal",
            PartState::Hover => "kit-5h-hover",
            PartState::Disabled => "kit-5h-disabled",
            PartState::Busy => "kit-5h-busy",
            PartState::Error => "kit-5h-error",
        };
        let ticks = [
            "09:00".into(),
            "10:00".into(),
            "11:00".into(),
            "12:00".into(),
            "13:00".into(),
            "14:00".into(),
        ];
        let used_pts = [
            [0.0, 0.0],
            [
                2.5,
                if state == PartState::Error {
                    96.0
                } else {
                    used
                },
            ],
        ];
        let prw_pts = [[0.0, 0.0], [2.5, used * 0.4]];
        let drawn = if state == PartState::Error {
            96.0
        } else {
            used
        };
        let summary = format!(
            "{:.0} % of 5h window used · Resets {RESET_HM}",
            drawn.round()
        );
        let plot = FiveHourPlot {
            id,
            start_ms: 0,
            now_h: 2.5,
            used: drawn,
            pace_now: 50.0,
            reset_hm: RESET_HM,
            ticks: &ticks,
            used_pts: &used_pts,
            builds_pts: &[],
            prwatch_pts: &prw_pts,
            has_split: true,
            summary: &summary,
        };
        let width = ui.available_width().min(theme::KIT_PLOT_WIDTH);
        ui.set_max_width(width);
        let _ = FiveHourChart::show(ui, &plot);
    }
}

pub struct GateControlsPart;

impl Part for GateControlsPart {
    fn id(&self) -> &'static str {
        "gate-controls"
    }

    fn title(&self) -> &'static str {
        "Pace gate controls"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "Two-column pace-gate numeric inputs with step arrows and corner slider."
    }

    fn settings(&self) -> Vec<Setting> {
        vec![
            Setting::number("points", 10.0, "Ahead at most percentage."),
            Setting::number("corner", 1.0, "How the curve turns at the calendar."),
        ]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Shown,
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. Gate controls save immediately and have no spinner."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let specs = [
            GateSpec {
                key: "points",
                line_key: Some("pause"),
                value: f64::from(fixture.number("points")),
                lo: -50.0,
                hi: 50.0,
                step: 1.0,
                unit: GateUnit::Pct,
                label: "Ahead at most",
                hover: "How far ahead of the calendar PR Watch may go.",
                note: "pause at 55 %".into(),
                then: None,
                bad: (state == PartState::Error).then(|| "Out of range".into()),
                read_only: false,
                amber: state == PartState::Error,
            },
            GateSpec {
                key: "corner",
                line_key: Some("pause"),
                value: f64::from(fixture.number("corner")),
                lo: 0.0,
                hi: 10.0,
                step: 0.1,
                unit: GateUnit::None,
                label: "Corner",
                hover: "How the curve turns where it meets the calendar.",
                note: "".into(),
                then: None,
                bad: None,
                read_only: false,
                amber: false,
            },
        ];
        if let Some(change) = GateControls::grid(ui, "kit-gate", &specs).changed {
            fixture.set(
                change.key,
                SettingValue::Number(change.value.to_string().parse().unwrap_or_default()),
            );
        }
    }
}

pub struct UsagePanelPart;

impl UsagePanelPart {
    fn state_ids(state: PartState) -> (&'static str, &'static str, &'static str) {
        match state {
            PartState::Normal => (
                "kit-usage-panel-normal",
                "kit-usage-panel-mode-normal",
                "kit-usage-panel-other-normal",
            ),
            PartState::Hover => (
                "kit-usage-panel-hover",
                "kit-usage-panel-mode-hover",
                "kit-usage-panel-other-hover",
            ),
            PartState::Disabled => (
                "kit-usage-panel-disabled",
                "kit-usage-panel-mode-disabled",
                "kit-usage-panel-other-disabled",
            ),
            PartState::Busy => (
                "kit-usage-panel-busy",
                "kit-usage-panel-mode-busy",
                "kit-usage-panel-other-busy",
            ),
            PartState::Error => (
                "kit-usage-panel-error",
                "kit-usage-panel-mode-error",
                "kit-usage-panel-other-error",
            ),
        }
    }

    fn sample_plot(id: &'static str, used: f64, error: bool, t: &theme::Palette) -> WeekPlot {
        WeekPlot {
            id,
            top: 104.0,
            week_colour: if error { t.red_mark } else { t.green_mark },
            day_marks: vec![(0.0, "Mon"), (50.0, "Thu"), (100.0, "Mon")],
            lit_day: None,
            staircase: vec![],
            daily_ladder: WeekChart::daily_ladder(),
            week_line: vec![],
            quiet_from: Some(92.0),
            pause_line: vec![[0.0, 10.0], [100.0, 100.0]],
            go_on_line: vec![],
            spend: None,
            ring: None,
            extra: vec![],
            extra_label: None,
            allowed: None,
            prwatch: vec![[0.0, 0.0], [50.0, used * 0.4]],
            builds: vec![],
            used: vec![[0.0, 0.0], [50.0, used]],
            ahead: vec![],
            run_out: None,
            five_h_limit: None,
            lit_line: None,
            tags: vec![],
        }
    }
}

impl Part for UsagePanelPart {
    fn id(&self) -> &'static str {
        "usage-panel"
    }

    fn places(&self) -> &'static [&'static str] {
        &["Usage", "Build usage"]
    }

    fn title(&self) -> &'static str {
        "Usage panel"
    }

    fn kind(&self) -> PartKind {
        PartKind::Card
    }

    fn note(&self) -> &'static str {
        "Shared usage pace panel with adaptive KPIs, view switcher, mode picker, chart, legend, other sources, and gate controls."
    }

    fn made_of(&self) -> &'static [&'static str] {
        &[
            "figures",
            "chart-pick",
            "week-chart",
            "legend",
            "gate-controls",
        ]
    }

    fn settings(&self) -> Vec<Setting> {
        vec![Setting::number(
            "used",
            48.0,
            "Current weekly usage percentage.",
        )]
    }

    fn states(&self) -> PartStates {
        PartStates {
            normal: StateEntry::Shown,
            hover: StateEntry::Lacks(
                "None. The usage panel tracks hover inside its chart and controls.",
            ),
            disabled: StateEntry::Shown,
            busy: StateEntry::Lacks("None. The usage panel renders completed snapshots only."),
            error: StateEntry::Shown,
        }
    }

    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        let t = theme::tokens(ui.ctx());
        let used = f64::from(fixture.number("used").clamp(0.0, 100.0));
        let (plot_id, mode_id, other_id) = Self::state_ids(state);
        let figs = [
            Figure {
                name: "5-hour window".into(),
                value: "24 %".into(),
                tone: Tone::Plain,
                pills: vec![],
                note: "Resets 15:00".into(),
            },
            Figure {
                name: "This week".into(),
                value: format!("{used:.0} %"),
                tone: if state == PartState::Error {
                    Tone::Red
                } else {
                    Tone::Plain
                },
                pills: vec![],
                note: "Resets Mon 07:00".into(),
            },
        ];
        let plot = Self::sample_plot(plot_id, used, state == PartState::Error, t);
        let labels = WeekLegendLabels {
            week_line: "The week's line",
            staircase: "Workdays",
            staircase_always: false,
            ahead: "At this pace",
            ring: "PR Watch goes on",
            extra: "Extra usage",
        };
        let swatches = week_legend(&plot, &labels, t);
        let options = ["Whole week", "Workdays", "Calendar"];
        let other = [OtherSourceRow {
            name: "Antigravity Gemini".into(),
            words: "12 % week used".into(),
            colour: t.muted,
        }];
        let width = ui.available_width().min(theme::KIT_PLOT_WIDTH);
        ui.set_max_width(width);
        let panel = UsagePanel {
            figures: &figs,
            error: (state == PartState::Error).then_some(("Usage read failed.", t.red)),
            view: UsageChartView::Week,
            has_5h: true,
            mode: Some(ModePicker {
                label: "PR Watch may use",
                id: mode_id,
                selected: "Calendar",
                options: &options,
                notes: &[],
                enabled: state != PartState::Disabled,
                follow: Some(FollowToggle {
                    label: "Follow the week's line",
                    hover: "",
                    on: false,
                    enabled: state != PartState::Disabled,
                    control: FollowControl::CheckBox,
                }),
            }),
            week_legend: Some(&swatches),
            other_sources_title: None,
            other_sources_id: other_id,
            other_sources: &other,
            separate_sections: false,
        };
        let _ = panel.show(
            ui,
            &mut (),
            |ui, _, ()| {
                let _ = WeekChart::show(ui, &plot);
            },
            |_, ()| {},
        );
    }
}
