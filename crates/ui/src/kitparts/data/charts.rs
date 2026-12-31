use crate::daychart::{DayChart, DayHour, DayPlot, DayTotals};
use crate::fivehourchart::{FiveHourChart, FiveHourPlot};
use crate::kit::{Fixture, Part, PartKind, PartState, PartStates, Setting, StateEntry};
use crate::theme;
use crate::usage;
use crate::weekchart::{AxisTag, RunOut, WeekChart, WeekPlot};
use egui::Ui;

const RESET_HM: &str = "14:00";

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
        usage::chart_pick(ui, "Week", fixture.bool("has_5h"));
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
            week_colour: if show_run_out {
                t.red_mark
            } else {
                t.green_mark
            },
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
                colour: if show_run_out {
                    t.red_mark
                } else {
                    t.green_mark
                },
                y: used_pct,
            }],
        };
        let width = ui.available_width().min(theme::KIT_PLOT_WIDTH);
        ui.set_max_width(width);
        WeekChart::show(ui, &plot);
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
        DayChart::show(ui, &plot);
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
        FiveHourChart::show(ui, &plot);
    }
}
