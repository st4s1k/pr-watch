// The shared week chart drawing (egui_plot): series, staircase, pace line, limit marks, hover hairlines and axis tags.
// Takes plain data so both the app's Usage pane and the devboard draw with the same code.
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

const CHART_HIGH: f32 = 200.0;
/// The percent axis's width, as "100 %" makes it: the plot keeps its width when the pointer's number takes that one's place
pub const AXIS: f32 = 46.0;
/// How near a number on the axis is to the pointer's, in %, before it is left out: about their half heights together
const NEAR: f64 = 10.0;
const LIT: f32 = 2.5; // a lit line's width
const TAG_HIGH: f32 = 18.0; // an axis tag's height: two tags are this far apart at least

/// An axis tag: its words, colour and the y it stands for
#[derive(Clone)]
pub struct AxisTag {
    pub words: String,
    pub colour: Color32,
    pub y: f64,
}

/// Where the week runs out: its x position and formatted time label
#[derive(Clone)]
pub struct RunOut {
    pub x: f64,
    pub label: String,
}

/// Plain data drawn by `WeekChart::show`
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

/// What `WeekChart::show` returns: the plot's response and the pointer position inside `0..=100`
pub struct WeekPlotOutcome {
    pub response: Response,
    pub hover: Option<PlotPoint>,
}

/// The shared week chart and axis helpers
pub struct WeekChart;

impl WeekChart {
    fn line_width(lit: Option<&str>, line: &str) -> f32 {
        if lit == Some(line) {
            LIT
        } else {
            1.0
        }
    }

    /// "43 %": a value on the percent axis, and the one the pointer's line gets there
    fn percent(v: f64) -> String {
        format!("{v:.0} %")
    }

    /// A dashed line on a plot (4 pt dashes), without hover interaction
    pub fn dashed_line(p: &mut PlotUi<'_>, path: Vec<[f64; 2]>, colour: Color32, width: f32) {
        p.line(
            Line::new("", PlotPoints::from(path))
                .allow_hover(false)
                .color(colour)
                .width(width)
                .style(LineStyle::Dashed { length: 4.0 }),
        );
    }

    /// The pause and go-on limit runs on a day chart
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

    /// Draws the week chart from plain `WeekPlot` data and returns its response and in-bounds hover point
    pub fn show(ui: &mut Ui, plot: &WeekPlot) -> WeekPlotOutcome {
        let t = theme::tokens(ui.ctx());
        let marks = plot.day_marks.clone();
        let x_marks = plot.day_marks.clone();
        let week = plot.week_colour;
        let lit_line = plot.lit_line.as_deref();
        let tag_at: Vec<f64> = plot.tags.iter().map(|tag| tag.y).collect();
        let held = Cell::new(None::<f64>);

        let prev_text = ui.visuals().override_text_color;
        ui.visuals_mut().override_text_color = Some(t.faint);
        let shown = Plot::new(plot.id)
            .height(CHART_HIGH)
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
            .default_y_bounds(0.0, plot.top)
            .reset() // the top follows the week: 104 %, and past 100 % the highest point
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
            .y_axis_formatter(|m, _| match held.get() {
                Some(y) if (y - m.value).abs() < NEAR => String::new(),
                _ if tag_at.iter().any(|y| (y - m.value).abs() < NEAR) => String::new(),
                _ => Self::percent(m.value),
            })
            .show(ui, |p| {
                let line =
                    |pts: Vec<[f64; 2]>| Line::new("", PlotPoints::from(pts)).allow_hover(false);
                if let Some([from, to]) = plot.lit_day {
                    p.span(Span::new("", from..=to).fill(DAY_HOVER));
                }
                p.line(
                    line(vec![[0.0, 0.0], [100.0, 100.0]])
                        .color(t.faint.gamma_multiply(0.7))
                        .width(1.0),
                );
                p.line(
                    line(plot.staircase.clone())
                        .color(t.red.gamma_multiply(0.8))
                        .width(if lit_line == Some("steps") { LIT } else { 1.0 })
                        .style(LineStyle::Dashed { length: 4.0 }),
                );
                for piece in &plot.plan_lines {
                    p.line(
                        line(piece.clone())
                            .color(t.builds)
                            .width(if lit_line == Some("builds") { LIT } else { 1.5 })
                            .style(LineStyle::Dashed { length: 6.0 }),
                    );
                }
                if !plot.week_line.is_empty() {
                    p.line(
                        line(plot.week_line.clone())
                            .color(t.builds)
                            .width(if lit_line == Some("builds") { LIT } else { 1.5 })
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
                    p.line(line(plot.extra.clone()).color(t.violet).width(2.0));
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
                        line(piece.to_vec())
                            .color(t.muted)
                            .width(1.5)
                            .style(LineStyle::Dashed { length: 6.0 }),
                    );
                }
                p.line(line(plot.prwatch.clone()).color(t.prwatch).width(1.5));
                p.line(line(plot.builds.clone()).color(t.builds).width(1.5));
                Area::under(p, &plot.used, 0.0, week, 0.14);
                p.line(line(plot.used.clone()).color(week).width(2.0));
                p.line(
                    line(plot.ahead.clone())
                        .color(week.gamma_multiply(0.7))
                        .width(1.5)
                        .style(LineStyle::Dotted { spacing: 5.0 }),
                );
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
                if let Some(ro) = &plot.run_out {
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
                let at = p.response().hover_pos().map(|pos| p.plot_from_screen(pos));
                if let Some(at) = at {
                    if (0.0..=100.0).contains(&at.x) {
                        p.vline(VLine::new("", at.x).color(t.faint).width(1.0));
                        held.set(Some(at.y));
                    }
                }
                at
            });
        ui.visuals_mut().override_text_color = prev_text;
        let rect = shown.response.rect;
        if let Some(y) = held.get() {
            let height = shown.transform.position_from_point_y(y);
            let frame = *shown.transform.frame();
            if (frame.top()..=frame.bottom()).contains(&height) {
                let dash = 8.0;
                let line = [pos2(frame.left(), height), pos2(frame.right(), height)];
                let gap = dash * (std::f32::consts::GOLDEN_RATIO - 1.0);
                let shapes = egui::Shape::dashed_line(&line, Stroke::new(1.0, week), dash, gap);
                ui.painter().with_clip_rect(frame).extend(shapes);
            }
            Self::on_axis(ui, rect, height, &Self::percent(y), week, false);
        }
        Self::axis_tags(ui, &shown.transform, plot.tags.clone());
        let hover = shown.inner.filter(|at| (0.0..=100.0).contains(&at.x));
        WeekPlotOutcome {
            response: shown.response,
            hover,
        }
    }

    /// `words` on the percent axis at the screen height `y`, as a trading chart writes its cursor's price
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

    /// The tags on the Y axis, left of the plot, plain coloured numbers; sorted by height and pushed apart so none covers another
    pub fn axis_tags(ui: &Ui, shown: &PlotTransform, mut all: Vec<AxisTag>) {
        all.sort_by(|a, b| b.y.total_cmp(&a.y));
        let frame = *shown.frame();
        let mut floor = f32::NEG_INFINITY;
        for t in &all {
            let y = shown.position_from_point_y(t.y).max(floor);
            floor = y + TAG_HIGH;
            if (frame.top()..=frame.bottom()).contains(&y) {
                let galley =
                    ui.painter()
                        .layout_no_wrap(t.words.clone(), semibold(SMALL), t.colour);
                let at = pos2(
                    frame.left() - galley.size().x - 4.0,
                    y - galley.size().y / 2.0,
                );
                ui.painter().galley(at, galley, t.colour);
            }
        }
    }
}
