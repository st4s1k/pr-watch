use crate::controls::{self, Barred};
use crate::parts::{grid, row};
use crate::theme::{self, regular, semibold, Palette, BODY, ROW_GAP, SECTION_BREAK, SMALL};
use crate::usage::{chart_pick, figures, keep_beside, keep_beside_list, legend, Figure, Swatch};
use crate::weekchart::{WeekChart, WeekPlot};
use crate::widgets;
use egui::{self, AsIdSalt, Color32, Id, Label, Response, RichText, Separator, Ui};
use egui_plot::PlotPoint;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UsageChartView {
    #[default]
    Week,
    Day,
    FiveHour,
}

impl UsageChartView {
    pub const ALL: [UsageChartView; 3] = [
        UsageChartView::Week,
        UsageChartView::Day,
        UsageChartView::FiveHour,
    ];

    pub fn word(self) -> &'static str {
        match self {
            UsageChartView::Week => "Week",
            UsageChartView::Day => "Day",
            UsageChartView::FiveHour => "5h",
        }
    }

    pub fn from_word(word: &str) -> Option<UsageChartView> {
        match word {
            "Week" => Some(UsageChartView::Week),
            "Day" => Some(UsageChartView::Day),
            "5h" => Some(UsageChartView::FiveHour),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct WeekLegendLabels {
    pub week_line: &'static str,
    pub staircase: &'static str,
    pub staircase_always: bool,
    pub ahead: &'static str,
    pub ring: &'static str,
    pub extra: &'static str,
}

pub fn week_legend(plot: &WeekPlot, labels: &WeekLegendLabels, t: &Palette) -> Vec<Swatch> {
    let mut marks = vec![Swatch::line("Week used", plot.week_colour)];
    if !plot.builds.is_empty() {
        marks.push(Swatch::line("Builds", t.mark(t.builds)));
    }
    if !plot.prwatch.is_empty() {
        marks.push(Swatch::line("PR Watch", t.prwatch_mark));
    }
    marks.push(Swatch::line("Calendar", t.guide));
    if !plot.daily_ladder.is_empty() {
        marks.push(Swatch::stepped("Daily budget", t.amber_mark));
    }
    if !plot.week_line.is_empty() {
        marks.push(Swatch::dashed(labels.week_line, t.mark(t.builds)));
    }
    if labels.staircase_always || !plot.staircase.is_empty() {
        marks.push(Swatch::dashed(labels.staircase, t.red_mark));
    }
    if !plot.ahead.is_empty() {
        marks.push(Swatch::dotted(labels.ahead, plot.week_colour));
    }
    if !plot.pause_line.is_empty() {
        marks.push(Swatch::dashed("Pause", t.violet_mark));
    }
    if !plot.go_on_line.is_empty() {
        marks.push(Swatch::dashed("Go on", t.green_mark));
    }
    if plot.spend.is_some() {
        marks.push(Swatch::band("Spend now", t.amber_mark));
    }
    if plot.ring.is_some() {
        marks.push(Swatch::ring(labels.ring, t.green_mark));
    }
    if plot.five_h_limit.is_some() {
        marks.push(Swatch::line("5h limit", t.violet_mark));
    }
    if !plot.extra.is_empty() {
        marks.push(Swatch::line(labels.extra, t.violet_mark));
    }
    marks
}

pub struct HoverRow {
    pub name: String,
    pub value: String,
    pub colour: Color32,
}

pub fn hover_grid(ui: &mut Ui, id: impl AsIdSalt, rows: &[HoverRow]) {
    let t = theme::tokens(ui.ctx());
    egui::Grid::new(id)
        .num_columns(2)
        .spacing(theme::GAP)
        .show(ui, |ui| {
            for item in rows {
                ui.label(
                    RichText::new(&item.name)
                        .font(regular(SMALL))
                        .color(item.colour),
                );
                ui.label(
                    RichText::new(&item.value)
                        .font(semibold(SMALL))
                        .color(t.text),
                );
                ui.end_row();
            }
        });
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayHit {
    pub start: i64,
    pub from: f64,
    pub to: f64,
    pub allowed: Option<[[f64; 2]; 2]>,
}

pub struct WeekInteraction {
    pub response: Response,
    pub hover: Option<PlotPoint>,
    pub clicked_day: Option<i64>,
}

#[track_caller]
pub fn week_interactive(
    ui: &mut Ui,
    lit_id: Id,
    plot: &mut WeekPlot,
    day_at: impl Fn(f64) -> Option<DayHit>,
    hover_ui: impl FnOnce(&mut Ui, f64, Option<DayHit>),
) -> WeekInteraction {
    let cached_x = ui.ctx().data(|d| d.get_temp::<f64>(lit_id));
    let hovered_day = cached_x.and_then(&day_at);
    plot.lit_day = hovered_day.map(|d| [d.from, d.to]);
    plot.allowed = hovered_day.and_then(|d| d.allowed);
    let outcome = WeekChart::show(ui, plot);
    let at = outcome.hover;
    let next_day = at.and_then(|pt| day_at(pt.x));
    let was_start = hovered_day.map(|d| d.start);
    let is_start = next_day.map(|d| d.start);
    ui.ctx().data_mut(|d| match at {
        Some(pt) if next_day.is_some() => {
            d.insert_temp(lit_id, pt.x);
        }
        _ => {
            d.remove::<f64>(lit_id);
        }
    });
    if was_start != is_start {
        ui.ctx().request_repaint();
    }
    let mut clicked_day = None;
    if let Some(pt) = at {
        if outcome.response.clicked() {
            clicked_day = next_day.map(|d| d.start);
        }
        outcome
            .response
            .clone()
            .on_hover_ui_at_pointer(|ui| hover_ui(ui, pt.x, next_day));
    }
    WeekInteraction {
        response: outcome.response,
        hover: at,
        clicked_day,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowControl {
    CheckBox,
    Switch,
}

pub struct FollowToggle<'a> {
    pub label: &'a str,
    pub hover: &'a str,
    pub on: bool,
    pub enabled: bool,
    pub control: FollowControl,
}

pub struct ModePicker<'a> {
    pub label: &'a str,
    pub id: &'a str,
    pub selected: &'a str,
    pub options: &'a [&'a str],
    pub notes: &'a [String],
    pub enabled: bool,
    pub follow: Option<FollowToggle<'a>>,
}

pub struct OtherSourceRow {
    pub name: String,
    pub words: String,
    pub colour: Color32,
}

pub struct UsagePanel<'a> {
    pub figures: &'a [Figure],
    pub error: Option<(&'a str, Color32)>,
    pub view: UsageChartView,
    pub has_5h: bool,
    pub mode: Option<ModePicker<'a>>,
    pub week_legend: Option<&'a [Swatch]>,
    pub other_sources_title: Option<&'a str>,
    pub other_sources_id: &'a str,
    pub other_sources: &'a [OtherSourceRow],
    pub separate_sections: bool,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct UsagePanelOutcome {
    pub view_picked: Option<UsageChartView>,
    pub mode_picked: Option<String>,
    pub follow_toggled: Option<bool>,
}

impl UsagePanel<'_> {
    fn gap(&self, ui: &mut Ui) {
        if self.separate_sections {
            ui.add(Separator::default().spacing(SECTION_BREAK));
        } else {
            ui.add_space(SECTION_BREAK);
        }
    }

    pub fn show<C>(
        &self,
        ui: &mut Ui,
        state: &mut C,
        chart: impl FnOnce(&mut Ui, UsageChartView, &mut C),
        gate: impl FnOnce(&mut Ui, &mut C),
    ) -> UsagePanelOutcome {
        let t = theme::tokens(ui.ctx());
        let mut out = UsagePanelOutcome::default();
        figures(ui, self.figures);
        if let Some((msg, colour)) = self.error {
            ui.add(Label::new(RichText::new(msg).font(semibold(BODY)).color(colour)).wrap());
        }
        self.gap(ui);
        let active = if !self.has_5h && self.view == UsageChartView::FiveHour {
            UsageChartView::Week
        } else {
            self.view
        };
        ui.horizontal_wrapped(|ui| {
            if let Some(picked) = chart_pick(ui, active.word(), self.has_5h) {
                if let Some(next) = UsageChartView::from_word(picked) {
                    out.view_picked = Some(next);
                }
            }
            if let Some(mode) = &self.mode {
                let mut draw_mode = |ui: &mut Ui| {
                    keep_beside_list(ui, mode.label, mode.id);
                    ui.label(RichText::new(mode.label).color(t.muted));
                    if let Some(picked) = controls::dropdown_with(
                        ui,
                        mode.id,
                        mode.selected,
                        mode.options,
                        mode.notes,
                        None,
                        &Barred::default(),
                    ) {
                        out.mode_picked = Some(picked);
                    }
                    if let Some(follow) = &mode.follow {
                        keep_beside(ui, follow.label, widgets::SWITCH_WIDTH);
                        let label = ui.label(RichText::new(follow.label).color(t.muted));
                        let mut on = follow.on;
                        let changed = ui
                            .add_enabled_ui(follow.enabled, |ui| match follow.control {
                                FollowControl::CheckBox => {
                                    widgets::switch(ui, &mut on, follow.label)
                                        .labelled_by(label.id)
                                        .changed()
                                }
                                FollowControl::Switch => {
                                    controls::switch(ui, &mut on, follow.label, follow.hover)
                                        .changed()
                                }
                            })
                            .inner;
                        if changed {
                            out.follow_toggled = Some(on);
                        }
                    }
                };
                if mode.enabled {
                    draw_mode(ui);
                } else {
                    ui.disable();
                    draw_mode(ui);
                }
            }
        });
        if active == UsageChartView::Week {
            if let Some(swatches) = self.week_legend {
                ui.horizontal_wrapped(|ui| legend(ui, swatches));
            }
        }
        ui.add_space(ROW_GAP);
        chart(ui, active, state);
        if !self.other_sources.is_empty() {
            self.gap(ui);
            if let Some(title) = self.other_sources_title {
                ui.label(RichText::new(title).font(semibold(SMALL)).color(t.muted));
            }
            grid(ui, self.other_sources_id, 2, |ui| {
                for other in self.other_sources {
                    row(ui, &other.name, |ui| {
                        ui.add(Label::new(RichText::new(&other.words).color(other.colour)).wrap());
                    });
                }
            });
        }
        self.gap(ui);
        gate(ui, state);
        out
    }
}
