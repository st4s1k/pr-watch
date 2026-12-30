use super::super::choices::Choices;
use crate::area::Area;
use crate::kit::{Fixture, Part, PartKind, PartState, PartStates, Setting, StateEntry};
use crate::theme;
use crate::usage::{self, Swatch};
use egui::Ui;
use egui_plot::Plot;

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
