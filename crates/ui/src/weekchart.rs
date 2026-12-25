use crate::area::Area;
use crate::parts::text_width;
use crate::theme::{self, semibold, CONTROL_CORNER, DAY_HOVER, QUIET_BAND, SMALL};
pub use crate::windowlimit::WindowLimit;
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
pub const Y_LABEL_FULL: f32 = 14.0;
const LIT: f32 = 2.5;
const TAG_HIGH: f32 = 18.0;
const LABEL_CLEARANCE: f32 = 1.0;
const LABEL_INSET: f32 = 4.0;
const RUN_OUT_GAP: f64 = 0.6;

#[derive(Clone, Copy)]
struct StackItem {
    target: f32,
    high: f32,
}

#[derive(Clone, Copy)]
struct Band {
    top: f32,
    bottom: f32,
}

#[derive(Clone, Copy)]
struct PinnedHover {
    y: f64,
    colour: Color32,
}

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
    pub daily_ladder: Vec<[f64; 2]>,
    pub week_line: Vec<[f64; 2]>,
    pub quiet_from: Option<f64>,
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
    pub run_out: Option<RunOut>,
    pub five_h_limit: Option<WindowLimit>,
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

    pub fn daily_ladder() -> Vec<[f64; 2]> {
        const DAY_X: f64 = 100.0 / 7.0;
        let mut pts = Vec::with_capacity(14);
        for d in 0..7u8 {
            let x0 = f64::from(d) * DAY_X;
            let x1 = (f64::from(d + 1) * DAY_X).min(100.0);
            pts.push([x0, x1]);
            pts.push([x1, x1]);
        }
        pts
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
            Self::dashed_line(
                p,
                run.clone(),
                t.violet_mark,
                Self::line_width(lit, "pause"),
            );
        }
        for run in go_on {
            Self::dashed_line(p, run.clone(), t.green_mark, Self::line_width(lit, "go_on"));
        }
    }

    pub fn show(ui: &mut Ui, plot: &WeekPlot) -> WeekPlotOutcome {
        let t = theme::tokens(ui.ctx());
        let held = Cell::new(None::<f64>);

        let prev_text = ui.visuals().override_text_color;
        ui.visuals_mut().override_text_color = Some(t.faint);
        let card_left = ui.max_rect().left();
        let axis_width = Self::axis_width(ui, plot.tags.iter().map(|tag| tag.words.as_str()));
        let plot_width = (ui.available_width() - axis_width - 8.0).max(1.0);
        let label_marks = Self::label_marks(ui, &plot.day_marks, plot_width);
        let bottom = Self::inset_floor(ui, 0.0, plot.top, CHART_HIGH);
        let frame = Self::frame(plot, t, axis_width, label_marks);
        let shown = frame.default_y_bounds(bottom, plot.top).show(ui, |p| {
            Self::guides(p, plot, t);
            Self::limits(p, plot, t);
            Self::usage(p, plot, t);
            Self::run_out(p, plot, t);
            Self::hover_line(p, t, &held)
        });
        ui.visuals_mut().override_text_color = prev_text;
        let pinned = held.get().map(|y| {
            Self::held_line(ui, &shown.transform, y, plot.week_colour);
            PinnedHover {
                y,
                colour: plot.week_colour,
            }
        });
        let tag_rects = Self::axis_stack(ui, &shown.transform, card_left, &plot.tags, pinned);
        Self::y_axis_labels(ui, &shown.transform, t.faint, &tag_rects);
        let spend = Self::spend_label(ui, &shown.transform, plot, t, &tag_rects);
        if let Some(lim) = &plot.five_h_limit {
            let taken: Vec<Rect> = tag_rects.iter().copied().chain(spend).collect();
            lim.draw(
                ui,
                &shown.transform,
                [&plot.pause_line, &plot.go_on_line, &plot.used],
                t,
                &taken,
            );
        }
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
            let right = center + w / 2.0;
            if left >= last_right + 4.0 && right <= width {
                kept.push((x, label));
                last_right = right;
            }
        }
        kept
    }

    fn frame(
        plot: &WeekPlot,
        t: &theme::Palette,
        axis_width: f32,
        label_marks: Vec<(f64, &'static str)>,
    ) -> Plot<'static> {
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
            .y_axis_formatter(|_, _| String::new())
    }

    fn line(pts: Vec<[f64; 2]>) -> Line<'static> {
        Line::new("", PlotPoints::from(pts))
            .allow_hover(false)
            .allow_band(false)
    }

    fn guides(p: &mut PlotUi<'_>, plot: &WeekPlot, t: &theme::Palette) {
        let lit_line = plot.lit_line.as_deref();
        if let Some([from, to]) = plot.lit_day {
            p.span(Span::new("", from..=to).fill(DAY_HOVER));
        }
        p.line(
            Self::line(vec![[0.0, 0.0], [100.0, 100.0]])
                .color(t.guide)
                .width(1.0),
        );
        if !plot.daily_ladder.is_empty() {
            p.line(
                Self::line(plot.daily_ladder.clone())
                    .color(t.amber_mark)
                    .width(1.25),
            );
        }
        if !plot.staircase.is_empty() {
            p.line(
                Self::line(plot.staircase.clone())
                    .color(t.red_mark.gamma_multiply(0.8))
                    .width(if lit_line == Some("steps") { LIT } else { 1.0 })
                    .style(LineStyle::Dashed { length: 4.0 }),
            );
        }
        if !plot.week_line.is_empty() {
            p.line(
                Self::line(plot.week_line.clone())
                    .color(t.mark(t.builds))
                    .width(Self::week_line_width(plot))
                    .style(LineStyle::Dashed { length: 6.0 }),
            );
        }
        if let Some(from) = plot.quiet_from {
            p.span(Span::new("", from..=100.0).fill(QUIET_BAND));
        }
    }

    fn limits(p: &mut PlotUi<'_>, plot: &WeekPlot, t: &theme::Palette) {
        let lit_line = plot.lit_line.as_deref();
        if let Some(spend) = &plot.spend {
            Area::between(p, &spend.base, &spend.top, t.amber_mark, 0.22);
            if let Some(end) = &spend.end {
                p.vline(
                    VLine::new("", end.x)
                        .color(t.amber_mark)
                        .width(1.0)
                        .style(LineStyle::Dashed { length: 4.0 }),
                );
                if !end.label.is_empty() {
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
        }
        if !plot.pause_line.is_empty() {
            Self::dashed_line(
                p,
                plot.pause_line.clone(),
                t.violet_mark,
                Self::line_width(lit_line, "pause"),
            );
        }
        if !plot.go_on_line.is_empty() {
            Self::dashed_line(
                p,
                plot.go_on_line.clone(),
                t.green_mark,
                Self::line_width(lit_line, "go_on"),
            );
        }
        if let Some(ring) = plot.ring {
            p.points(
                Points::new("", vec![ring])
                    .shape(MarkerShape::Circle)
                    .radius(5.0)
                    .filled(false)
                    .color(t.green_mark),
            );
        }
        if !plot.extra.is_empty() {
            p.line(
                Self::line(plot.extra.clone())
                    .color(t.violet_mark)
                    .width(2.0),
            );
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
        if !Self::covers_full_hundred(&plot.staircase) {
            p.hline(
                HLine::new("", 100.0)
                    .color(t.red_mark.gamma_multiply(0.8))
                    .width(1.0)
                    .style(LineStyle::Dashed { length: 4.0 }),
            );
        }
        if let Some(piece) = plot.allowed {
            p.line(
                Self::line(piece.to_vec())
                    .color(t.muted)
                    .width(1.5)
                    .style(LineStyle::Dashed { length: 6.0 }),
            );
        }
    }

    fn covers_full_hundred(staircase: &[[f64; 2]]) -> bool {
        let (Some(first), Some(last)) = (staircase.first(), staircase.last()) else {
            return false;
        };
        let (min_x, max_x) = (first[0].min(last[0]), first[0].max(last[0]));
        min_x <= 1e-6
            && max_x >= 100.0 - 1e-6
            && staircase.iter().all(|p| (p[1] - 100.0).abs() < 1e-6)
    }

    fn usage(p: &mut PlotUi<'_>, plot: &WeekPlot, t: &theme::Palette) {
        let week = plot.week_colour;
        if !plot.prwatch.is_empty() {
            p.line(
                Self::line(plot.prwatch.clone())
                    .color(t.prwatch_mark)
                    .width(1.5),
            );
        }
        if !plot.builds.is_empty() {
            p.line(
                Self::line(plot.builds.clone())
                    .color(t.mark(t.builds))
                    .width(1.5),
            );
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
                    .color(week)
                    .width(1.5)
                    .style(LineStyle::Dotted { spacing: 5.0 }),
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
                .color(t.red_mark)
                .width(1.0)
                .style(LineStyle::Dashed { length: 4.0 }),
        );
        let words = format!("Runs out {}", ro.label);
        let room = (ro.x - RUN_OUT_GAP) * p.transform().dpos_dvalue_x();
        let wide = f64::from(text_width(p.ctx(), &words, semibold(SMALL)));
        let (x, anchor) = if room > wide {
            (ro.x - RUN_OUT_GAP, egui::Align2::RIGHT_BOTTOM)
        } else {
            (ro.x + RUN_OUT_GAP, egui::Align2::LEFT_BOTTOM)
        };
        p.text(
            Text::new(
                "",
                PlotPoint::new(x, 2.0),
                RichText::new(words).font(semibold(SMALL)).color(t.red),
            )
            .anchor(anchor),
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

    fn held_line(ui: &Ui, shown: &PlotTransform, y: f64, week: Color32) {
        let height = shown.position_from_point_y(y);
        let frame = *shown.frame();
        if (frame.top()..=frame.bottom()).contains(&height) {
            let dash = 8.0;
            let line = [pos2(frame.left(), height), pos2(frame.right(), height)];
            let gap = dash * (std::f32::consts::GOLDEN_RATIO - 1.0);
            let shapes = egui::Shape::dashed_line(&line, Stroke::new(1.0, week), dash, gap);
            ui.painter().with_clip_rect(frame).extend(shapes);
        }
    }

    pub fn on_axis(
        ui: &Ui,
        chart: Rect,
        y: f32,
        words: &str,
        colour: Color32,
        inside: bool,
    ) -> Rect {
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
        tag
    }

    fn item_gap(a: f32, b: f32) -> f32 {
        TAG_HIGH.max(f32::midpoint(a, b) + 2.0)
    }

    fn pack_band(items: &[StackItem], band: Band) -> Option<Vec<f32>> {
        if items.is_empty() {
            return Some(Vec::new());
        }
        let mut ys = vec![0.0; items.len()];
        ys[0] = items[0].target.max(band.top + items[0].high / 2.0);
        for i in 1..items.len() {
            let sep = Self::item_gap(items[i - 1].high, items[i].high);
            ys[i] = items[i].target.max(ys[i - 1] + sep);
        }
        let last = items.len() - 1;
        ys[last] = ys[last].min(band.bottom - items[last].high / 2.0);
        for i in (0..last).rev() {
            let sep = Self::item_gap(items[i].high, items[i + 1].high);
            ys[i] = ys[i].min(ys[i + 1] - sep);
        }
        if ys[0] - items[0].high / 2.0 < band.top - 0.5
            || ys[last] + items[last].high / 2.0 > band.bottom + 0.5
        {
            return None;
        }
        Some(ys)
    }

    fn stack_centers(items: &[StackItem], band: Band, pinned: Option<StackItem>) -> Vec<f32> {
        if let Some(pin) = pinned {
            let mut best: Option<(f32, Vec<f32>)> = None;
            for split in 0..=items.len() {
                let above_bottom = if split > 0 {
                    let prev = items[split - 1];
                    pin.target - Self::item_gap(prev.high, pin.high) + prev.high / 2.0
                } else {
                    band.bottom
                };
                let below_top = if split < items.len() {
                    let next = items[split];
                    pin.target + Self::item_gap(pin.high, next.high) - next.high / 2.0
                } else {
                    band.top
                };
                let Some(mut ys) = Self::pack_band(
                    &items[..split],
                    Band {
                        top: band.top,
                        bottom: above_bottom.min(band.bottom),
                    },
                ) else {
                    continue;
                };
                let Some(below) = Self::pack_band(
                    &items[split..],
                    Band {
                        top: below_top.max(band.top),
                        bottom: band.bottom,
                    },
                ) else {
                    continue;
                };
                ys.extend(below);
                let cost: f32 = ys
                    .iter()
                    .zip(items)
                    .map(|(y, item)| (y - item.target).abs())
                    .sum();
                if best.as_ref().is_none_or(|(best_cost, _)| cost < *best_cost) {
                    best = Some((cost, ys));
                }
            }
            if let Some((_, ys)) = best {
                return ys;
            }
        }
        if let Some(ys) = Self::pack_band(items, band) {
            return ys;
        }
        let mut ys = Vec::with_capacity(items.len());
        let mut prev_y = f32::NEG_INFINITY;
        let mut prev_high = 0.0_f32;
        for item in items {
            let y = if ys.is_empty() {
                item.target.max(band.top + item.high / 2.0)
            } else {
                item.target
                    .max(prev_y + Self::item_gap(prev_high, item.high))
            };
            ys.push(y);
            prev_y = y;
            prev_high = item.high;
        }
        ys
    }

    fn axis_stack(
        ui: &Ui,
        shown: &PlotTransform,
        min_left: f32,
        all: &[AxisTag],
        pinned: Option<PinnedHover>,
    ) -> Vec<Rect> {
        let frame = *shown.frame();
        let mut rects = Vec::new();
        let pinned_item = pinned.and_then(|pin| {
            let y = shown.position_from_point_y(pin.y);
            if !(frame.top()..=frame.bottom()).contains(&y) {
                return None;
            }
            let rect = Self::on_axis(ui, frame, y, &Self::percent(pin.y), pin.colour, false);
            rects.push(rect);
            Some(StackItem {
                target: y,
                high: rect.height(),
            })
        });
        let mut visible: Vec<(&AxisTag, f32, std::sync::Arc<egui::Galley>)> = all
            .iter()
            .filter_map(|tag| {
                let target = shown.position_from_point_y(tag.y);
                if !(frame.top()..=frame.bottom()).contains(&target) {
                    return None;
                }
                let galley =
                    ui.painter()
                        .layout_no_wrap(tag.words.clone(), semibold(SMALL), tag.colour);
                Some((tag, target, galley))
            })
            .collect();
        visible.sort_by(|a, b| b.0.y.total_cmp(&a.0.y));
        let items: Vec<StackItem> = visible
            .iter()
            .map(|(_, target, galley)| StackItem {
                target: *target,
                high: galley.size().y,
            })
            .collect();
        let band = Band {
            top: frame.top(),
            bottom: frame.bottom(),
        };
        let centers = Self::stack_centers(&items, band, pinned_item);
        for ((tag, _, galley), center_y) in visible.into_iter().zip(centers) {
            let size = galley.size();
            let at = pos2(
                (frame.left() - size.x - 4.0).max(min_left),
                center_y - size.y / 2.0,
            );
            rects.push(Rect::from_min_size(at, size));
            ui.painter().galley(at, galley, tag.colour);
        }
        rects
    }

    fn y_axis_labels(ui: &Ui, shown: &PlotTransform, ink: Color32, blocked: &[Rect]) {
        let frame = *shown.frame();
        let font = ui.style().text_styles[&egui::TextStyle::Body].clone();
        for v in [0.0, 50.0, 100.0] {
            let y = shown.position_from_point_y(v);
            if !(frame.top()..=frame.bottom()).contains(&y) {
                continue;
            }
            let galley = ui
                .painter()
                .layout_no_wrap(Self::percent(v), font.clone(), ink);
            let size = galley.size();
            let at = pos2(frame.left() - size.x - 6.0, y - size.y / 2.0);
            let rect = Rect::from_min_size(at, size);
            if blocked
                .iter()
                .any(|r| r.expand(LABEL_CLEARANCE).intersects(rect))
            {
                continue;
            }
            ui.painter().galley(at, galley, ink);
        }
    }

    fn spend_label(
        ui: &Ui,
        shown: &PlotTransform,
        plot: &WeekPlot,
        t: &theme::Palette,
        blocked: &[Rect],
    ) -> Option<Rect> {
        let spend = plot.spend.as_ref()?;
        if spend.label.is_empty() {
            return None;
        }
        let &[x, y] = spend.top.get(spend.top.len() / 4).or(spend.top.first())?;
        let frame = *shown.frame();
        let galley = ui
            .painter()
            .layout_no_wrap(spend.label.clone(), semibold(SMALL), t.amber);
        let size = galley.size();
        if size.x + 8.0 > frame.width() || size.y + 4.0 > frame.height() {
            return None;
        }
        let pos = shown.position_from_point(&PlotPoint::new(x, (y + 3.0).min(plot.top - 2.0)));
        let most = frame.right() - size.x - LABEL_INSET;
        let mut left = (pos.x - size.x / 2.0).clamp(frame.left() + LABEL_INSET, most);
        if let Some(end) = &spend.end {
            let line = shown.position_from_point(&PlotPoint::new(end.x, y)).x;
            let after = line + LABEL_INSET;
            if left < after && line < left + size.x + LABEL_INSET {
                left = if after <= most {
                    after
                } else {
                    line - size.x - LABEL_INSET
                };
            }
        }
        let top = (pos.y - size.y).clamp(frame.top() + 2.0, frame.bottom() - size.y - 2.0);
        let rect = Rect::from_min_size(pos2(left, top), size);
        if blocked.iter().any(|r| r.intersects(rect)) {
            return None;
        }
        ui.painter()
            .with_clip_rect(frame)
            .galley(rect.min, galley, t.amber);
        Some(rect)
    }
}
