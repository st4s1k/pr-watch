use crate::area::Area;
use crate::theme::{self, semibold, CONTROL_CORNER, DAY_HOVER, QUIET_BAND, SMALL};
use egui::{
    self, pos2, vec2, Color32, CornerRadius, Rect, Response, RichText, Stroke, StrokeKind, Ui,
};
use egui_plot::{
    GridMark, HLine, Line, LineStyle, MarkerShape, Plot, PlotPoint, PlotPoints, PlotTransform,
    PlotUi, Points, Span, Text, VLine,
};
use std::cell::Cell;
use std::rc::Rc;

const CHART_HIGH: f32 = 200.0;
pub const AXIS: f32 = 46.0;
const NEAR: f64 = 10.0;
const LIT: f32 = 2.5;
const TAG_HIGH: f32 = 18.0;

#[derive(Clone)]
pub struct AxisTag {
    pub words: String,
    pub colour: Color32,
    pub y: f64,
}

#[derive(Clone)]
pub struct RunOut {
    pub x: f64,
    pub label: String,
}

#[derive(Clone)]
pub struct SpendBand {
    pub base: Vec<[f64; 2]>,
    pub top: Vec<[f64; 2]>,
    pub label: String,
    pub end: Option<RunOut>,
}

pub struct WeekPlot {
    pub id: &'static str,
    pub top: f64,
    pub week_colour: Color32,
    pub day_marks: Vec<(f64, &'static str)>,
    pub lit_day: Option<[f64; 2]>,
    pub staircase: Vec<[f64; 2]>,
    pub plan_lines: Vec<Vec<[f64; 2]>>,
    pub week_line: Vec<[f64; 2]>,
    pub quiet_from: Option<f64>,
    pub free_at: Option<f64>,
    pub pause_line: Vec<[f64; 2]>,
    pub go_on_line: Vec<[f64; 2]>,
    pub spend: Option<SpendBand>,
    pub ring: Option<[f64; 2]>,
    pub extra: Vec<[f64; 2]>,
    pub extra_label: Option<String>,
    pub allowed: Option<[[f64; 2]; 2]>,
    pub prwatch: Vec<[f64; 2]>,
    pub builds: Vec<[f64; 2]>,
    pub used: Vec<[f64; 2]>,
    pub ahead: Vec<[f64; 2]>,
    pub wait_dot: Option<[f64; 2]>,
    pub run_out: Option<RunOut>,
    pub lit_line: Option<String>,
    pub tags: Vec<AxisTag>,
}

pub struct WeekPlotOutcome {
    pub response: Response,
    pub hover: Option<PlotPoint>,
    pub tag_rects: Vec<Rect>,
}

pub struct WeekChart;

impl WeekChart {
    fn line_width(lit: Option<&str>, line: &str) -> f32 {
        if lit == Some(line) {
            LIT
        } else {
            1.0
        }
    }

    pub fn week_line_width(plot: &WeekPlot) -> f32 {
        let lit = plot.lit_line.as_deref();
        if lit == Some("builds") || (plot.staircase.is_empty() && lit == Some("steps")) {
            LIT
        } else {
            1.5
        }
    }

    pub fn percent(v: f64) -> String {
        format!("{v:.0} %")
    }

    pub fn inset_floor(ui: &Ui, floor: f64, top: f64, high: f32) -> f64 {
        let row = ui.text_style_height(&egui::TextStyle::Body);
        let half = row / 2.0 + 1.0;
        let plot_high = high - 2.0 * row;
        floor - (top - floor) * f64::from(half / (plot_high - half))
    }

    pub fn axis_width<'a>(ui: &Ui, words: impl Iterator<Item = &'a str>) -> f32 {
        let ink = theme::tokens(ui.ctx()).faint;
        words
            .map(|words| {
                ui.painter()
                    .layout_no_wrap(words.to_string(), semibold(SMALL), ink)
                    .size()
                    .x
                    + 6.0
            })
            .fold(AXIS, f32::max)
    }

    pub fn dashed_line(p: &mut PlotUi<'_>, path: Vec<[f64; 2]>, colour: Color32, width: f32) {
        p.line(
            Line::new("", PlotPoints::from(path))
                .allow_hover(false)
                .color(colour)
                .width(width)
                .style(LineStyle::Dashed { length: 4.0 }),
        );
    }

    pub fn day_limits(
        p: &mut PlotUi<'_>,
        pause: &[Vec<[f64; 2]>],
        go_on: &[Vec<[f64; 2]>],
        lit: Option<&str>,
    ) {
        let t = theme::tokens(p.ctx());
        for run in pause {
            Self::dashed_line(p, run.clone(), t.amber, Self::line_width(lit, "pause"));
        }
        for run in go_on {
            Self::dashed_line(p, run.clone(), t.green, Self::line_width(lit, "go_on"));
        }
    }

    pub fn show(ui: &mut Ui, plot: &WeekPlot) -> WeekPlotOutcome {
        let t = theme::tokens(ui.ctx());
        let tag_at: Vec<f64> = plot.tags.iter().map(|tag| tag.y).collect();
        let held = Cell::new(None::<f64>);

        let prev_text = ui.visuals().override_text_color;
        ui.visuals_mut().override_text_color = Some(t.faint);
        let card_left = ui.max_rect().left();
        let axis_width = Self::axis_width(ui, plot.tags.iter().map(|tag| tag.words.as_str()));
        let plot_width = (ui.available_width() - axis_width - 8.0).max(1.0);
        let label_marks = Self::label_marks(ui, &plot.day_marks, plot_width);
        let bottom = Self::inset_floor(ui, 0.0, plot.top, CHART_HIGH);
        let frame = Self::frame(plot, t, &held, tag_at, axis_width, label_marks);
        let shown = frame.default_y_bounds(bottom, plot.top).show(ui, |p| {
            Self::guides(p, plot, t);
            Self::limits(p, plot, t);
            Self::usage(p, plot, t);
            Self::run_out(p, plot, t);
            Self::hover_line(p, t, &held)
        });
        ui.visuals_mut().override_text_color = prev_text;
        if let Some(y) = held.get() {
            Self::held_line(
                ui,
                &shown.transform,
                shown.response.rect,
                y,
                plot.week_colour,
            );
        }
        let tag_rects = Self::axis_tags(ui, &shown.transform, card_left, &plot.tags);
        let hover = shown.inner.filter(|at| (0.0..=100.0).contains(&at.x));
        WeekPlotOutcome {
            response: shown.response,
            hover,
            tag_rects,
        }
    }

    fn label_marks(
        ui: &Ui,
        marks: &[(f64, &'static str)],
        plot_width: f32,
    ) -> Vec<(f64, &'static str)> {
        let font = ui.style().text_styles[&egui::TextStyle::Body].clone();
        let ink = theme::tokens(ui.ctx()).faint;
        let width = f64::from(plot_width);
        let mut kept = Vec::with_capacity(marks.len());
        let mut last_right = f64::NEG_INFINITY;
        for &(x, label) in marks {
            let w = f64::from(
                ui.painter()
                    .layout_no_wrap(label.to_string(), font.clone(), ink)
                    .size()
                    .x,
            );
            let center = (x / 100.0) * width;
            let left = center - w / 2.0;
            if left >= last_right + 4.0 {
                kept.push((x, label));
                last_right = center + w / 2.0;
            }
        }
        kept
    }

    fn frame<'a>(
        plot: &WeekPlot,
        t: &theme::Palette,
        held: &'a Cell<Option<f64>>,
        tag_at: Vec<f64>,
        axis_width: f32,
        label_marks: Vec<(f64, &'static str)>,
    ) -> Plot<'a> {
        let marks: Rc<[(f64, &'static str)]> = plot.day_marks.as_slice().into();
        let x_marks: Rc<[(f64, &'static str)]> = label_marks.into();
        Plot::new(plot.id)
            .height(CHART_HIGH)
            .show_background(false)
            .allow_drag(false)
            .allow_zoom(false)
            .allow_scroll(false)
            .allow_boxed_zoom(false)
            .allow_double_click_reset(false)
            .show_crosshair(false)
            .grid_color(t.hair)
            .y_axis_min_width(axis_width)
            .default_x_bounds(0.0, 100.0)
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
            .y_grid_spacer(|_| {
                [0.0, 50.0, 100.0]
                    .map(|v| GridMark {
                        value: v,
                        step_size: 50.0,
                    })
                    .to_vec()
            })
            .x_axis_formatter(move |m, _| {
                x_marks
                    .iter()
                    .find(|(x, _)| (x - m.value).abs() < 0.01)
                    .map(|d| d.1.to_string())
                    .unwrap_or_default()
            })
            .y_axis_formatter(move |m, _| match held.get() {
                Some(y) if (y - m.value).abs() < NEAR => String::new(),
                _ if tag_at.iter().any(|y| (y - m.value).abs() < NEAR) => String::new(),
                _ => Self::percent(m.value),
            })
    }

    fn line(pts: Vec<[f64; 2]>) -> Line<'static> {
        Line::new("", PlotPoints::from(pts)).allow_hover(false)
    }

    fn guides(p: &mut PlotUi<'_>, plot: &WeekPlot, t: &theme::Palette) {
        let lit_line = plot.lit_line.as_deref();
        if let Some([from, to]) = plot.lit_day {
            p.span(Span::new("", from..=to).fill(DAY_HOVER));
        }
        p.line(
            Self::line(vec![[0.0, 0.0], [100.0, 100.0]])
                .color(t.faint.gamma_multiply(0.7))
                .width(1.0),
        );
        if !plot.staircase.is_empty() {
            p.line(
                Self::line(plot.staircase.clone())
                    .color(t.red.gamma_multiply(0.8))
                    .width(if lit_line == Some("steps") { LIT } else { 1.0 })
                    .style(LineStyle::Dashed { length: 4.0 }),
            );
        }
        let builds_width = if lit_line == Some("builds") { LIT } else { 1.5 };
        for piece in &plot.plan_lines {
            p.line(
                Self::line(piece.clone())
                    .color(t.builds)
                    .width(builds_width)
                    .style(LineStyle::Dashed { length: 6.0 }),
            );
        }
        if !plot.week_line.is_empty() {
            p.line(
                Self::line(plot.week_line.clone())
                    .color(t.builds)
                    .width(Self::week_line_width(plot))
                    .style(LineStyle::Dashed { length: 6.0 }),
            );
        }
        if let Some(from) = plot.quiet_from {
            p.span(Span::new("", from..=100.0).fill(QUIET_BAND));
        }
        if let Some(x) = plot.free_at {
            p.vline(
                VLine::new("", x)
                    .color(t.faint)
                    .width(Self::line_width(lit_line, "free")),
            );
        }
    }

    fn limits(p: &mut PlotUi<'_>, plot: &WeekPlot, t: &theme::Palette) {
        let lit_line = plot.lit_line.as_deref();
        if let Some(spend) = &plot.spend {
            Area::between(p, &spend.base, &spend.top, t.amber, 0.22);
            if let Some(&[x, y]) = spend.top.get(spend.top.len() / 4).or(spend.top.first()) {
                p.text(
                    Text::new(
                        "",
                        PlotPoint::new(x, (y + 3.0).min(plot.top - 2.0)),
                        RichText::new(&spend.label)
                            .font(semibold(SMALL))
                            .color(t.amber),
                    )
                    .anchor(egui::Align2::CENTER_BOTTOM),
                );
            }
            if let Some(end) = &spend.end {
                p.vline(
                    VLine::new("", end.x)
                        .color(t.amber)
                        .width(1.0)
                        .style(LineStyle::Dashed { length: 4.0 }),
                );
                let (x, anchor) = if end.x > 74.0 {
                    (end.x - 0.8, egui::Align2::RIGHT_CENTER)
                } else {
                    (end.x + 0.8, egui::Align2::LEFT_CENTER)
                };
                p.text(
                    Text::new(
                        "",
                        PlotPoint::new(x, 34.0),
                        RichText::new(&end.label)
                            .font(semibold(SMALL))
                            .color(t.amber),
                    )
                    .anchor(anchor),
                );
            }
        }
        if !plot.pause_line.is_empty() {
            Self::dashed_line(
                p,
                plot.pause_line.clone(),
                t.amber,
                Self::line_width(lit_line, "pause"),
            );
        }
        if !plot.go_on_line.is_empty() {
            Self::dashed_line(
                p,
                plot.go_on_line.clone(),
                t.green,
                Self::line_width(lit_line, "go_on"),
            );
        }
        if let Some(ring) = plot.ring {
            p.points(
                Points::new("", vec![ring])
                    .shape(MarkerShape::Circle)
                    .radius(5.0)
                    .filled(false)
                    .color(t.green),
            );
        }
        if !plot.extra.is_empty() {
            p.line(Self::line(plot.extra.clone()).color(t.violet).width(2.0));
            if let Some(label) = &plot.extra_label {
                p.text(
                    Text::new(
                        "",
                        PlotPoint::new(99.4, plot.top),
                        RichText::new(label).color(t.faint),
                    )
                    .anchor(egui::Align2::RIGHT_TOP),
                );
            }
        }
        p.hline(
            HLine::new("", 100.0)
                .color(t.red.gamma_multiply(0.8))
                .width(1.0)
                .style(LineStyle::Dashed { length: 4.0 }),
        );
        if let Some(piece) = plot.allowed {
            p.line(
                Self::line(piece.to_vec())
                    .color(t.muted)
                    .width(1.5)
                    .style(LineStyle::Dashed { length: 6.0 }),
            );
        }
    }

    fn usage(p: &mut PlotUi<'_>, plot: &WeekPlot, t: &theme::Palette) {
        let week = plot.week_colour;
        if !plot.prwatch.is_empty() {
            p.line(Self::line(plot.prwatch.clone()).color(t.prwatch).width(1.5));
        }
        if !plot.builds.is_empty() {
            p.line(Self::line(plot.builds.clone()).color(t.builds).width(1.5));
        }
        if plot.used.len() >= 2 {
            Area::under(p, &plot.used, 0.0, week, 0.14);
        }
        if !plot.used.is_empty() {
            p.line(Self::line(plot.used.clone()).color(week).width(2.0));
        }
        if !plot.ahead.is_empty() {
            p.line(
                Self::line(plot.ahead.clone())
                    .color(week.gamma_multiply(0.7))
                    .width(1.5)
                    .style(LineStyle::Dotted { spacing: 5.0 }),
            );
        }
        if let Some(dot) = plot.wait_dot {
            p.points(
                Points::new("", vec![dot])
                    .shape(MarkerShape::Circle)
                    .radius(3.0)
                    .filled(true)
                    .color(t.builds),
            );
        }
        if let Some([x, y]) = plot.used.last().copied() {
            p.points(
                Points::new("", vec![[x, y]])
                    .shape(MarkerShape::Circle)
                    .radius(4.0)
                    .filled(true)
                    .color(week),
            );
        }
    }

    fn run_out(p: &mut PlotUi<'_>, plot: &WeekPlot, t: &theme::Palette) {
        let Some(ro) = &plot.run_out else {
            return;
        };
        p.vline(
            VLine::new("", ro.x)
                .color(t.red)
                .width(1.0)
                .style(LineStyle::Dashed { length: 4.0 }),
        );
        p.text(
            Text::new(
                "",
                PlotPoint::new(ro.x - 0.6, 2.0),
                RichText::new(format!("Runs out {}", ro.label))
                    .font(semibold(SMALL))
                    .color(t.red),
            )
            .anchor(egui::Align2::RIGHT_BOTTOM),
        );
    }

    fn hover_line(
        p: &mut PlotUi<'_>,
        t: &theme::Palette,
        held: &Cell<Option<f64>>,
    ) -> Option<PlotPoint> {
        let at = p.response().hover_pos().map(|pos| p.plot_from_screen(pos));
        if let Some(at) = at {
            if (0.0..=100.0).contains(&at.x) {
                p.vline(VLine::new("", at.x).color(t.faint).width(1.0));
                held.set(Some(at.y.max(0.0)));
            }
        }
        at
    }

    fn held_line(ui: &Ui, shown: &PlotTransform, rect: Rect, y: f64, week: Color32) {
        let height = shown.position_from_point_y(y);
        let frame = *shown.frame();
        if (frame.top()..=frame.bottom()).contains(&height) {
            let dash = 8.0;
            let line = [pos2(frame.left(), height), pos2(frame.right(), height)];
            let gap = dash * (std::f32::consts::GOLDEN_RATIO - 1.0);
            let shapes = egui::Shape::dashed_line(&line, Stroke::new(1.0, week), dash, gap);
            ui.painter().with_clip_rect(frame).extend(shapes);
        }
        Self::on_axis(ui, rect, height, &Self::percent(y), week, false);
    }

    pub fn on_axis(ui: &Ui, chart: Rect, y: f32, words: &str, colour: Color32, inside: bool) {
        let t = theme::tokens(ui.ctx());
        let paint = ui.painter();
        let galley = paint.layout_no_wrap(words.to_string(), semibold(SMALL), colour);
        let size = galley.size() + vec2(8.0, 2.0);
        let left = if inside {
            chart.left() + 4.0
        } else {
            chart.left() - size.x - 2.0
        };
        let tag = Rect::from_min_size(pos2(left, y - size.y / 2.0), size);
        paint.rect(
            tag,
            CornerRadius::same(CONTROL_CORNER),
            t.raised,
            Stroke::new(1.0, colour),
            StrokeKind::Inside,
        );
        paint.galley(tag.min + vec2(4.0, 1.0), galley, colour);
    }

    pub fn axis_tags(ui: &Ui, shown: &PlotTransform, min_left: f32, all: &[AxisTag]) -> Vec<Rect> {
        let mut ordered: Vec<&AxisTag> = all.iter().collect();
        ordered.sort_by(|a, b| b.y.total_cmp(&a.y));
        let frame = *shown.frame();
        let mut floor = f32::NEG_INFINITY;
        let mut rects = Vec::new();
        for t in ordered {
            let y = shown.position_from_point_y(t.y).max(floor);
            floor = y + TAG_HIGH;
            if (frame.top()..=frame.bottom()).contains(&y) {
                let galley =
                    ui.painter()
                        .layout_no_wrap(t.words.clone(), semibold(SMALL), t.colour);
                let size = galley.size();
                let at = pos2(
                    (frame.left() - size.x - 4.0).max(min_left),
                    y - size.y / 2.0,
                );
                rects.push(Rect::from_min_size(at, size));
                ui.painter().galley(at, galley, t.colour);
            }
        }
        rects
    }
}
