use crate::area::Area;
use crate::theme::{self, regular, semibold, Palette, Tone, SMALL};
use crate::usage::{legend, Swatch};
use crate::weekchart::{WeekChart, Y_LABEL_FULL};
use crate::whole::Whole;
use egui::{self, vec2, Align2, Color32, Rect, Response, RichText, Ui};
use egui_plot::{
    AxisHints, GridMark, HLine, Line, LineStyle, MarkerShape, Plot, PlotPoint, PlotPoints,
    PlotTransform, PlotUi, Points, Text, VLine,
};

const CHART_HIGH: f32 = 230.0;
const X_LABEL_FULL: f32 = 40.0;
const EPS: f64 = 1e-9;
const HUNDRED: [[f64; 2]; 2] = [[0.0, 100.0], [5.0, 100.0]];
const PACE: [[f64; 2]; 2] = [[0.0, 0.0], [5.0, 100.0]];
const RESET_AT: PlotPoint = PlotPoint { x: 0.15, y: 92.0 };

pub struct FiveHourPlot<'a> {
    pub id: &'a str,
    pub start_ms: i64,
    pub now_h: f64,
    pub used: f64,
    pub pace_now: f64,
    pub reset_hm: &'a str,
    pub ticks: &'a [String; 6],
    pub used_pts: &'a [[f64; 2]],
    pub builds_pts: &'a [[f64; 2]],
    pub prwatch_pts: &'a [[f64; 2]],
    pub has_split: bool,
    pub summary: &'a str,
}

pub struct FiveHourChart;

impl FiveHourChart {
    pub fn pace_tone(used: f64, pace_now: f64) -> Tone {
        if used >= 100.0 {
            Tone::Red
        } else if used > pace_now {
            Tone::Amber
        } else {
            Tone::Green
        }
    }

    fn height_at(path: &[[f64; 2]], x: f64) -> f64 {
        if path.is_empty() {
            return 0.0;
        }
        if x <= path[0][0] {
            return path[0][1];
        }
        for pair in path.windows(2) {
            if x <= pair[1][0] {
                let span = (pair[1][0] - pair[0][0]).max(1e-9);
                return pair[0][1] + (pair[1][1] - pair[0][1]) * (x - pair[0][0]) / span;
            }
        }
        path.last().map_or(0.0, |p| p[1])
    }

    fn legend(plot: &FiveHourPlot<'_>, t: &Palette) -> Vec<Swatch> {
        let mut marks = vec![
            Swatch::line(
                "5h used",
                t.mark(Self::pace_tone(plot.used, plot.pace_now).colour(t)),
            ),
            Swatch::dashed("5h pace", t.muted),
        ];
        if plot.has_split {
            if !plot.builds_pts.is_empty() {
                marks.push(Swatch::band("Builds", t.mark(t.builds)));
            }
            marks.extend([
                Swatch::band("PR Watch", t.prwatch_mark),
                Swatch::band("Your sessions", t.sessions_mark),
            ]);
        }
        marks
    }

    pub fn show(ui: &mut Ui, plot: &FiveHourPlot<'_>) -> Response {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| legend(ui, &Self::legend(plot, t)));
        let tone_text = Self::pace_tone(plot.used, plot.pace_now).colour(t);
        let tone_mark = t.mark(tone_text);
        let ticks = plot.ticks.clone();
        let bottom = WeekChart::inset_floor(ui, 0.0, 104.0, CHART_HIGH);
        let prev_text = ui.visuals().override_text_color;
        ui.visuals_mut().override_text_color = Some(t.faint);
        let shown = Plot::new(plot.id)
            .width(ui.available_width().max(1.0))
            .height(CHART_HIGH)
            .show_background(false)
            .allow_drag(false)
            .allow_zoom(false)
            .allow_scroll(false)
            .allow_boxed_zoom(false)
            .allow_double_click_reset(false)
            .show_crosshair(false)
            .grid_color(t.edge)
            .default_x_bounds(0.0, 5.25)
            .default_y_bounds(bottom, 104.0)
            .reset()
            .x_grid_spacer(|_| {
                (0..=5)
                    .map(|h| GridMark {
                        value: f64::from(h),
                        step_size: 1.0,
                    })
                    .collect()
            })
            .y_grid_spacer(|_| {
                [0.0, 25.0, 50.0, 75.0, 100.0]
                    .into_iter()
                    .map(|value| GridMark {
                        value,
                        step_size: 25.0,
                    })
                    .collect()
            })
            .custom_x_axes(vec![AxisHints::new_x()
                .label_spacing(0.0..=X_LABEL_FULL)
                .formatter(move |m, _| {
                    let h = m.value.round();
                    if (m.value - h).abs() < 1e-6 && (0.0..=5.0).contains(&h) {
                        ticks[Whole::count(h).min(5)].clone()
                    } else {
                        String::new()
                    }
                })])
            .custom_y_axes(vec![AxisHints::new_y()
                .min_thickness(36.0)
                .label_spacing(0.0..=Y_LABEL_FULL)
                .formatter(|m, _| {
                    let v = m.value.round();
                    if (m.value - v).abs() < 1e-6 && [0.0, 25.0, 50.0, 75.0, 100.0].contains(&v) {
                        format!("{v:.0} %")
                    } else {
                        String::new()
                    }
                })])
            .show(ui, |p| Self::draw_series(p, t, plot, tone_mark));
        ui.visuals_mut().override_text_color = prev_text;
        Self::used_label(ui, &shown.transform, plot, tone_text);
        if let Some(at) = shown.inner.filter(|at| (0.0..=5.0).contains(&at.x)) {
            shown
                .response
                .clone()
                .on_hover_ui_at_pointer(|ui| Self::hover(ui, plot, at.x));
        }
        if !plot.summary.is_empty() {
            ui.add(egui::Label::new(RichText::new(plot.summary).color(t.muted)).wrap());
        }
        shown.response
    }

    fn draw_series(
        p: &mut PlotUi<'_>,
        t: &Palette,
        plot: &FiveHourPlot<'_>,
        tone_colour: Color32,
    ) -> Option<PlotPoint> {
        let line = |pts: Vec<[f64; 2]>| Line::new("", PlotPoints::from(pts)).allow_hover(false);
        if plot.has_split {
            if plot.builds_pts.is_empty() {
                if !plot.used_pts.is_empty() {
                    Area::under(p, plot.used_pts, 0.0, t.sessions_mark, 0.5);
                }
                if !plot.prwatch_pts.is_empty() {
                    Area::under(p, plot.prwatch_pts, 0.0, t.prwatch_mark, 0.75);
                }
            } else {
                for (band, colour) in [
                    (plot.used_pts, t.sessions_mark),
                    (plot.prwatch_pts, t.prwatch_mark),
                    (plot.builds_pts, t.mark(t.builds)),
                ] {
                    Area::under(p, band, 0.0, colour, 0.85);
                    p.line(line(band.to_vec()).color(t.bg).width(1.0));
                }
            }
        }
        p.hline(
            HLine::new("", 100.0)
                .color(t.red_mark.gamma_multiply(0.8))
                .width(1.0)
                .style(LineStyle::Dashed { length: 4.0 }),
        );
        p.line(
            line(PACE.to_vec())
                .color(t.muted)
                .width(1.5)
                .style(LineStyle::Dashed { length: 6.0 }),
        );
        p.line(line(plot.used_pts.to_vec()).color(tone_colour).width(2.0));
        if let Some(last) = plot.used_pts.last().copied() {
            p.points(
                Points::new("", vec![last])
                    .shape(MarkerShape::Circle)
                    .radius(4.0)
                    .filled(true)
                    .color(tone_colour),
            );
        }
        if !plot.reset_hm.is_empty() {
            p.text(
                Text::new(
                    "",
                    RESET_AT,
                    RichText::new(Self::reset_words(plot))
                        .font(regular(SMALL))
                        .color(t.faint),
                )
                .anchor(Align2::LEFT_CENTER)
                .allow_hover(false),
            );
        }
        let at = p.response().hover_pos().map(|pos| p.plot_from_screen(pos));
        if let Some(at) = at.filter(|at| (0.0..=5.0).contains(&at.x)) {
            p.vline(VLine::new("", at.x).color(t.faint).width(1.0));
        }
        at
    }

    fn reset_words(plot: &FiveHourPlot<'_>) -> String {
        format!("Resets {}", plot.reset_hm)
    }

    fn rises_through(path: &[[f64; 2]], shown: &PlotTransform, rect: Rect) -> bool {
        let (low, high) = (
            shown.value_from_position(rect.left_bottom()),
            shown.value_from_position(rect.right_top()),
        );
        path.first()
            .zip(path.last())
            .is_some_and(|(first, last)| low.x <= last[0] && high.x >= first[0])
            && Self::height_at(path, low.x) <= high.y
            && Self::height_at(path, high.x) >= low.y
    }

    fn used_label(ui: &Ui, shown: &PlotTransform, plot: &FiveHourPlot<'_>, ink: Color32) {
        let Some(&[x, y]) = plot.used_pts.last() else {
            return;
        };
        let words = |text: String, font| ui.painter().layout_no_wrap(text, font, ink);
        let share = words(
            format!("{:.0} %", plot.used.round().max(0.0)),
            semibold(SMALL),
        );
        let reset = words(Self::reset_words(plot), regular(SMALL)).size();
        let reset = Align2::LEFT_CENTER.anchor_size(shown.position_from_point(&RESET_AT), reset);
        let dot = shown.position_from_point(&PlotPoint::new(x, y));
        let frame = *shown.frame();
        let clear_of_dot = theme::GAP + vec2(theme::TIGHT_GAP, theme::TIGHT_GAP);
        let hits = |rect: &Rect| {
            let lines = [&HUNDRED[..], &PACE[..], plot.used_pts]
                .into_iter()
                .filter(|path| Self::rises_through(path, shown, *rect))
                .count();
            let covered = reset.intersects(*rect) && !plot.reset_hm.is_empty();
            (!frame.contains_rect(*rect), covered, lines)
        };
        let place = [
            Align2::RIGHT_BOTTOM,
            Align2::LEFT_BOTTOM,
            Align2::LEFT_TOP,
            Align2::RIGHT_TOP,
        ]
        .map(|anchor| {
            let away = -anchor.to_sign() * clear_of_dot;
            let rect = anchor.anchor_size(dot + away, share.size());
            rect.translate(vec2((frame.right() - rect.right()).min(0.0), 0.0))
        })
        .into_iter()
        .min_by_key(hits);
        if let Some(rect) = place {
            ui.painter().galley(rect.min, share, ink);
        }
    }

    fn clock_at(start_hm: &str, x: f64) -> Option<String> {
        let (h, m) = start_hm.split_once(':')?;
        let base = h.parse::<usize>().ok()? * 60 + m.parse::<usize>().ok()?;
        let mins = (base + Whole::count((x * 60.0).round())) % (24 * 60);
        Some(format!("{:02}:{:02}", mins / 60, mins % 60))
    }

    fn hover(ui: &mut Ui, plot: &FiveHourPlot<'_>, x: f64) {
        let t = theme::tokens(ui.ctx());
        let pace = (x / 5.0 * 100.0).clamp(0.0, 100.0);
        let hour_idx = Whole::count(x.floor()).min(5);
        let heading = Self::clock_at(&plot.ticks[0], x)
            .unwrap_or_else(|| format!("{} (+{x:.1} h)", plot.ticks[hour_idx]));
        ui.label(RichText::new(heading).font(semibold(SMALL)).color(t.text));
        egui::Grid::new(("five hour hover", plot.start_ms))
            .num_columns(2)
            .spacing(theme::GAP)
            .show(ui, |ui| {
                ui.label(RichText::new("5h pace").font(regular(SMALL)).color(t.muted));
                ui.label(
                    RichText::new(format!("{pace:.0} %"))
                        .font(semibold(SMALL))
                        .color(t.text),
                );
                ui.end_row();
                if x <= plot.now_h + EPS {
                    let used = Self::height_at(plot.used_pts, x);
                    ui.label(
                        RichText::new("5h used")
                            .font(regular(SMALL))
                            .color(Self::pace_tone(plot.used, plot.pace_now).colour(t)),
                    );
                    ui.label(
                        RichText::new(format!("{used:.0} %"))
                            .font(semibold(SMALL))
                            .color(t.text),
                    );
                    ui.end_row();
                }
            });
    }
}
