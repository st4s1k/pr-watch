// The Usage pane's chart: PR Watch's use of the week against its budget, in one of two views (the week, or the day from this
// Mac's midnight), drawn from what `prw` worked out (`UsageView`, every curve and every time said). It draws with the
// toolkit's chart parts (`prw_ui::weekchart`, `area`, `usage`) as the devboard's Usage card does: the budget line dashed
// amber, the go-on line dashed green, the use so far green over its area, the path from now at PR Watch's usual pace
// dotted, a ring where passes pause and go on, a red line where the week runs out and a grey one where the budget catches up.
use crate::usage::{UsageMark, UsageView};
use eframe::egui::{self, pos2, Align2, RichText, Stroke, Ui};
use egui_plot::{
    GridMark, Line, LineStyle, MarkerShape, Plot, PlotPoint, PlotPoints, Points, Text, VLine,
};
use prw_ui::area::Area;
use prw_ui::theme::{self, semibold};
use prw_ui::usage::{legend, Swatch};
use prw_ui::weekchart::{WeekChart, AXIS};
use std::cell::Cell;

/// How near a number on the axis is to the pointer's, in %, before it is left out: about their half heights together.
const NEAR: f64 = 0.06;

/// One view of the chart.
pub struct UsageChartView<'a> {
    pub view: &'a UsageView,
}

impl UsageChartView<'_> {
    /// What each line of the picture is, in its colour: the budget, the go-on line only while the resume row is on, the use,
    /// the usual pace and the rings.
    pub fn swatches(&self, ui: &Ui) -> Vec<Swatch> {
        let t = theme::tokens(ui.ctx());
        let view = self.view;
        let mut all = vec![Swatch::dashed("Budget line", t.amber)];
        if view.resume.is_some() {
            all.push(Swatch::dashed("Goes on at", t.green));
        }
        all.push(Swatch::line("Use so far", t.green));
        if view.zig.is_some() {
            all.push(Swatch::dotted("At its usual pace", t.muted));
        }
        if !view.rings.is_empty() {
            all.push(Swatch::ring("Pauses and goes on", t.amber));
        }
        all
    }

    /// The legend, the picture and the words under it.
    pub fn show(&self, ui: &mut Ui) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| legend(ui, &self.swatches(ui)));
        ui.add_space(theme::ROW_GAP);
        self.plot(ui);
        for text in &self.view.texts {
            let colour = if text.starts_with("runs out") {
                t.red
            } else {
                t.muted
            };
            ui.label(RichText::new(text).color(colour));
        }
    }

    /// A time of the picture, on its line at the top: where the week runs out in red, where the budget catches up in grey.
    fn time_on(p: &mut egui_plot::PlotUi<'_>, mark: &UsageMark, top: f64, colour: egui::Color32) {
        WeekChart::dashed_line(p, vec![[mark.x, 0.0], [mark.x, top]], colour, 1.0);
        let at = Align2::CENTER_TOP;
        let word = RichText::new(&mark.time).color(colour);
        p.text(Text::new("", PlotPoint::new(mark.x.clamp(8.0, 92.0), top), word).anchor(at));
    }

    fn plot(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let view = self.view;
        let marks: Vec<(f64, String)> = view
            .xticks
            .iter()
            .map(|tick| (tick.x, tick.label.clone()))
            .collect();
        let x_marks = marks.clone();
        let ticks = view.yticks.clone();
        let y_ticks = view.yticks.clone();
        let held = Cell::new(None::<f64>);
        let pointer = &held;
        let span = (view.ymax - view.ymin).max(1.0);
        let prev = ui.visuals().override_text_color;
        ui.visuals_mut().override_text_color = Some(t.faint);
        let shown = Plot::new((
            "usage chart",
            &view.name,
            view.ymin.to_bits(),
            view.ymax.to_bits(),
        ))
        .height(theme::USAGE_PLOT_HIGH)
        .show_background(false)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .show_crosshair(false)
        .grid_color(t.hair)
        .y_axis_min_width(AXIS)
        .default_x_bounds(0.0, 100.0)
        .default_y_bounds(view.ymin, view.ymax)
        .reset()
        .x_grid_spacer(move |_| {
            marks
                .iter()
                .map(|(x, _)| GridMark {
                    value: *x,
                    step_size: 100.0,
                })
                .collect()
        })
        .y_grid_spacer(move |_| {
            ticks
                .iter()
                .map(|y| GridMark {
                    value: *y,
                    step_size: span,
                })
                .collect()
        })
        .x_axis_formatter(move |mark, _| {
            x_marks
                .iter()
                .find(|(x, _)| (x - mark.value).abs() < 0.01)
                .map(|(_, label)| label.clone())
                .unwrap_or_default()
        })
        .y_axis_formatter(move |mark, _| match pointer.get() {
            Some(y) if (y - mark.value).abs() < NEAR * span => String::new(),
            _ if y_ticks.iter().any(|y| (y - mark.value).abs() < 0.01) => {
                format!("{:.0} %", mark.value)
            }
            _ => String::new(),
        })
        .show(ui, |p| {
            let line = |points: &[[f64; 2]]| {
                Line::new("", PlotPoints::from(points.to_vec())).allow_hover(false)
            };
            p.line(
                line(&view.budget)
                    .color(t.amber)
                    .width(2.0)
                    .style(LineStyle::Dashed { length: 6.0 }),
            );
            if let Some(&[x, y]) = view.budget.get(view.budget.len().saturating_sub(1) * 4 / 5) {
                let word = RichText::new("budget").color(t.amber);
                let at = PlotPoint::new(x, y + span * 0.05);
                p.text(Text::new("", at, word).anchor(Align2::CENTER_BOTTOM));
            }
            if let Some(go_on) = &view.resume {
                WeekChart::dashed_line(p, go_on.clone(), t.green, 1.5);
            }
            Area::under(p, &view.used, view.ymin, t.green, 0.18);
            p.line(line(&view.used).color(t.green).width(2.5));
            if let Some(zig) = &view.zig {
                p.line(
                    line(zig)
                        .color(t.muted)
                        .width(1.5)
                        .style(LineStyle::Dotted { spacing: 4.0 }),
                );
            }
            if let (Some(catch), Some([now, _])) = (&view.catch, view.now) {
                let level = catch.y.unwrap_or(view.ymin);
                WeekChart::dashed_line(p, vec![[now, level], [catch.x, level]], t.muted, 1.0);
            }
            if let Some(catch) = &view.catch {
                Self::time_on(p, catch, view.ymax, t.muted);
            }
            if let Some(out) = &view.out {
                Self::time_on(p, out, view.ymax, t.red);
            }
            for ring in &view.rings {
                p.points(
                    Points::new("", vec![[ring.x, ring.y]])
                        .shape(MarkerShape::Circle)
                        .radius(3.5)
                        .filled(false)
                        .color(t.amber),
                );
            }
            if let Some([x, y]) = view.now {
                p.points(
                    Points::new("", vec![[x, y]])
                        .shape(MarkerShape::Circle)
                        .radius(4.0)
                        .filled(true)
                        .color(t.green),
                );
                let word = RichText::new(format!("now {y} %"))
                    .font(semibold(theme::SMALL))
                    .color(t.text);
                let at = PlotPoint::new(x + 1.5, y - span * 0.04);
                p.text(Text::new("", at, word).anchor(Align2::LEFT_TOP));
            }
            let at = p.response().hover_pos().map(|pos| p.plot_from_screen(pos));
            if let Some(at) = at.filter(|at| (0.0..=100.0).contains(&at.x)) {
                p.vline(VLine::new("", at.x).color(t.faint).width(1.0));
                pointer.set(Some(at.y));
            }
        });
        ui.visuals_mut().override_text_color = prev;
        if let Some(y) = held.get() {
            let height = shown.transform.position_from_point_y(y);
            let frame = *shown.transform.frame();
            if (frame.top()..=frame.bottom()).contains(&height) {
                let words = format!("{y:.1} %");
                WeekChart::on_axis(ui, shown.response.rect, height, &words, t.green, false);
                let line = [pos2(frame.left(), height), pos2(frame.right(), height)];
                ui.painter().with_clip_rect(frame).line_segment(
                    line,
                    Stroke::new(theme::KIT_STROKE, t.green.gamma_multiply(0.5)),
                );
            }
        }
    }
}
