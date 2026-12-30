use crate::gatecontrols::{GateControls, GateSpec, GateUnit};
use crate::kit::{
    Fixture, Part, PartKind, PartState, PartStates, Setting, SettingValue, StateEntry,
};
use crate::theme::{self, Tone};
use crate::usage::{self, Figure, FigurePill};
use crate::usagepanel::{
    week_legend, FollowControl, FollowToggle, ModePicker, OtherSourceRow, UsageChartView,
    UsagePanel, WeekLegendLabels,
};
use crate::weekchart::{WeekChart, WeekPlot};
use egui::Ui;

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
        panel.show(
            ui,
            &mut (),
            |ui, _, ()| {
                WeekChart::show(ui, &plot);
            },
            |_, ()| {},
        );
    }
}
