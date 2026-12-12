use crate::area::Area;
use crate::clock::Clock;
use crate::curve::WEEK_MS;
use crate::gate::{pace_ms, At};
use crate::paths::Paths;
use crate::reader::usage::Usage;
use crate::usage::{legend, Swatch};
use crate::whole::Whole;
use eframe::egui::{self, Align2, RichText, Ui};
use egui_plot::{
    AxisHints, GridMark, HLine, Line, LineStyle, MarkerShape, Plot, PlotPoint, PlotPoints, Points,
    Text, VLine,
};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use prw_ui::theme::{self, regular, semibold, Palette, Tone, BODY, SMALL};

const FIVE_HOURS_MS: i64 = 5 * 3600 * 1000;
const HOUR_MS: i64 = 3600 * 1000;
const DAY_MS: i64 = 24 * 3600 * 1000;
const CHART_HIGH: f32 = 230.0;
const Y_LABEL_FULL: f32 = 14.0;
const EPS: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayClip {
    pub x0: f64,
    pub x1: f64,
    pub left_in: bool,
    pub right_in: bool,
}

#[derive(Clone, Debug)]
pub struct FiveHour {
    pub start_ms: i64,
    pub end_ms: i64,
    pub now_h: f64,
    pub used: f64,
    pub pace_now: f64,
    pub start_hm: String,
    pub reset_hm: String,
    pub ticks: [String; 6],
    pub used_pts: Vec<At>,
    pub builds_pts: Vec<At>,
    pub prwatch_pts: Vec<At>,
    pub has_split: bool,
    pub builds_pct: f64,
    pub prwatch_pct: f64,
    pub sessions_pct: f64,
}

fn hm(ms: i64, tz: &TimeZone) -> String {
    Timestamp::from_millisecond(ms).map_or_else(
        |_| String::new(),
        |t| t.to_zoned(tz.clone()).strftime("%H:%M").to_string(),
    )
}

fn climb(path: &[At], a: f64, b: f64) -> f64 {
    if path.is_empty() || b <= a {
        return 0.0;
    }
    let mut walk = vec![[a, Paths(path).height_at(a)]];
    walk.extend(path.iter().filter(|p| p[0] >= a && p[0] < b));
    walk.push([b, Paths(path).height_at(b)]);
    walk.windows(2).map(|w| (w[1][1] - w[0][1]).max(0.0)).sum()
}

fn whole_non_neg(v: f64) -> f64 {
    let r = v.round();
    if r <= 0.0 {
        0.0
    } else {
        r
    }
}

struct Curves {
    used_pts: Vec<At>,
    builds_pts: Vec<At>,
    prwatch_pts: Vec<At>,
    has_split: bool,
    builds_pct: f64,
    prwatch_pct: f64,
    sessions_pct: f64,
}

impl FiveHour {
    pub fn of(u: &Usage, tz: &TimeZone) -> Option<FiveHour> {
        let line = u.line()?;
        if line.no_window {
            return None;
        }
        let used = line.window?.clamp(0.0, 100.0);
        let end_ms = line.window_reset_at?;
        let start_ms = end_ms - FIVE_HOURS_MS;
        let now_ms = Self::now_ms(u, tz).clamp(start_ms, end_ms);
        let now_h = ((now_ms - start_ms).to_f64().unwrap_or(0.0) / HOUR_MS.to_f64().unwrap_or(1.0))
            .clamp(0.0, 5.0);
        let pace_now = (now_h / 5.0 * 100.0).clamp(0.0, 100.0);
        let ticks = std::array::from_fn(|i| {
            let h = i64::try_from(i).unwrap_or(0);
            hm(start_ms + h * HOUR_MS, tz)
        });
        let start_hm = ticks[0].clone();
        let reset_hm = if ticks[5].is_empty() {
            line.window_resets.clone()
        } else {
            ticks[5].clone()
        };
        let curves = Self::curves(u, tz, start_ms, now_ms, now_h, used);
        Some(FiveHour {
            start_ms,
            end_ms,
            now_h,
            used,
            pace_now,
            start_hm,
            reset_hm,
            ticks,
            used_pts: curves.used_pts,
            builds_pts: curves.builds_pts,
            prwatch_pts: curves.prwatch_pts,
            has_split: curves.has_split,
            builds_pct: curves.builds_pct,
            prwatch_pct: curves.prwatch_pct,
            sessions_pct: curves.sessions_pct,
        })
    }

    fn now_ms(u: &Usage, tz: &TimeZone) -> i64 {
        if let Some(pace) = pace_ms(u, tz) {
            return pace.now;
        }
        if let Some(s) = u.series() {
            if let (Some(start), Some(last)) = (Clock::iso(&s.start, tz), s.points.last()) {
                return start + Whole::of(last[0] / 100.0 * WEEK_MS);
            }
        }
        Timestamp::now().as_millisecond()
    }

    fn curves(
        u: &Usage,
        tz: &TimeZone,
        start_ms: i64,
        now_ms: i64,
        now_h: f64,
        used: f64,
    ) -> Curves {
        let fallback = || Curves {
            used_pts: vec![[0.0, 0.0], [now_h, used]],
            builds_pts: vec![],
            prwatch_pts: vec![],
            has_split: false,
            builds_pct: 0.0,
            prwatch_pct: 0.0,
            sessions_pct: 0.0,
        };
        let Some(s) = u.series() else {
            return fallback();
        };
        let Some(week_start) = Clock::iso(&s.start, tz) else {
            return fallback();
        };
        let x_of = |ms: i64| (ms - week_start).to_f64().unwrap_or(0.0) / WEEK_MS * 100.0;
        let x_start = x_of(start_ms);
        let x_now = x_of(now_ms);
        if x_now <= x_start + EPS || s.points.is_empty() {
            return fallback();
        }
        let mut xs = vec![x_start];
        xs.extend(
            s.points
                .iter()
                .map(|p| p[0])
                .filter(|&x| x > x_start && x < x_now),
        );
        xs.push(x_now);
        let total_all = climb(&s.points, x_start, x_now);
        if total_all <= EPS {
            return fallback();
        }
        let has_split = !s.builds.is_empty() || !s.prwatch.is_empty();
        let scale = used / total_all;
        let total_builds = climb(&s.builds, x_start, x_now);
        let total_prwatch = climb(&s.prwatch, x_start, x_now);
        let builds_pct = total_builds.min(total_all) * scale;
        let prwatch_pct = total_prwatch.min((total_all - total_builds).max(0.0)) * scale;
        let sessions_pct = (used - builds_pct - prwatch_pct).max(0.0);
        let span_x = (FIVE_HOURS_MS.to_f64().unwrap_or(1.0) / WEEK_MS) * 100.0;
        let mut used_pts = Vec::with_capacity(xs.len());
        let mut builds_pts = Vec::with_capacity(xs.len());
        let mut prwatch_pts = Vec::with_capacity(xs.len());
        for x in xs {
            let h = ((x - x_start) / span_x * 5.0).clamp(0.0, 5.0);
            let d_a = climb(&s.points, x_start, x);
            let y_all = (d_a * scale).clamp(0.0, 100.0);
            used_pts.push([h, y_all]);
            if has_split {
                let d_b = climb(&s.builds, x_start, x);
                let d_p = climb(&s.prwatch, x_start, x);
                let y_b = (d_b.min(d_a) * scale).clamp(0.0, y_all);
                let y_p = ((d_b + d_p).min(d_a) * scale).clamp(y_b, y_all);
                builds_pts.push([h, y_b]);
                prwatch_pts.push([h, y_p]);
            }
        }
        Curves {
            used_pts,
            builds_pts,
            prwatch_pts,
            has_split,
            builds_pct,
            prwatch_pct,
            sessions_pct,
        }
    }

    pub fn pace_tone(&self) -> Tone {
        if self.used >= 100.0 {
            Tone::Red
        } else if self.used > self.pace_now {
            Tone::Amber
        } else {
            Tone::Green
        }
    }

    pub fn summary(&self) -> String {
        let used_whole = whole_non_neg(self.used);
        let split_str = if self.has_split {
            let b = whole_non_neg(self.builds_pct).min(used_whole);
            let p = whole_non_neg(self.prwatch_pct).min((used_whole - b).max(0.0));
            let s = whole_non_neg(used_whole - b - p);
            format!(" (Builds {b:.0} %, PR Watch {p:.0} %, Your sessions {s:.0} %)")
        } else {
            String::new()
        };
        let diff = (self.used - self.pace_now).round();
        let pace_str = if diff > 0.0 {
            format!("{diff:.0} % over 5h pace")
        } else if diff < 0.0 {
            format!("{:.0} % under 5h pace", -diff)
        } else {
            "on 5h pace".to_string()
        };
        format!(
            "{used_whole:.0} % of 5h window used{split_str} \u{b7} {pace_str} \u{b7} Resets {}",
            self.reset_hm
        )
    }

    pub fn day_clip(&self, day_start_ms: i64, day_from: f64, day_to: f64) -> Option<DayClip> {
        let day_end_ms = day_start_ms + DAY_MS;
        if self.end_ms <= day_start_ms || self.start_ms >= day_end_ms {
            return None;
        }
        let day_ms_f = DAY_MS.to_f64()?;
        let to_x = |ms: i64| {
            day_from + (ms - day_start_ms).to_f64().unwrap_or(0.0) / day_ms_f * (day_to - day_from)
        };
        let x0 = to_x(self.start_ms).max(day_from);
        let x1 = to_x(self.end_ms).min(day_to);
        (x1 > x0).then_some(DayClip {
            x0,
            x1,
            left_in: self.start_ms >= day_start_ms,
            right_in: self.end_ms <= day_end_ms,
        })
    }

    pub fn legend(&self, t: &Palette) -> Vec<Swatch> {
        let mut marks = vec![
            Swatch::line("5h used", self.pace_tone().colour(t)),
            Swatch::dashed("5h pace", t.muted),
        ];
        if self.has_split {
            marks.extend([
                Swatch::band("Builds", t.builds),
                Swatch::band("PR Watch", t.prwatch),
                Swatch::band("Your sessions", t.sessions),
            ]);
        }
        marks
    }

    pub fn day_summary(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let used = whole_non_neg(self.used);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::ROW_GAP;
            ui.label(
                RichText::new(format!(
                    "Active 5h window ({}\u{2013}{}):",
                    self.start_hm, self.reset_hm
                ))
                .color(t.faint),
            );
            ui.label(
                RichText::new(format!("{used:.0} %"))
                    .font(semibold(BODY))
                    .color(t.violet),
            );
            ui.label(RichText::new(format!("used \u{b7} Resets {}", self.reset_hm)).color(t.faint));
        });
    }

    pub fn show(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| legend(ui, &self.legend(t)));
        let tone_colour = self.pace_tone().colour(t);
        let ticks = self.ticks.clone();
        ui.visuals_mut().override_text_color = Some(t.faint);
        let shown = Plot::new("five hour chart")
            .id(egui::Id::unique(("five hour chart", self.start_ms)))
            .height(CHART_HIGH)
            .show_background(false)
            .allow_drag(false)
            .allow_zoom(false)
            .allow_scroll(false)
            .allow_boxed_zoom(false)
            .allow_double_click_reset(false)
            .show_crosshair(false)
            .grid_color(t.edge)
            .default_x_bounds(0.0, 5.0)
            .default_y_bounds(0.0, 104.0)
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
            .x_axis_formatter(move |m, _| {
                let h = m.value.round();
                if (m.value - h).abs() < 1e-6 && (0.0..=5.0).contains(&h) {
                    ticks[Whole::count(h).min(5)].clone()
                } else {
                    String::new()
                }
            })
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
            .show(ui, |p| {
                let line = |pts: Vec<At>| Line::new("", PlotPoints::from(pts)).allow_hover(false);
                if self.has_split {
                    for (band, colour) in [
                        (&self.used_pts, t.sessions),
                        (&self.prwatch_pts, t.prwatch),
                        (&self.builds_pts, t.builds),
                    ] {
                        Area::under(p, band, 0.0, colour, 0.85);
                        p.line(line(band.clone()).color(t.bg).width(1.0));
                    }
                }
                p.hline(
                    HLine::new("", 100.0)
                        .color(t.red.gamma_multiply(0.8))
                        .width(1.0)
                        .style(LineStyle::Dashed { length: 4.0 }),
                );
                p.line(
                    line(vec![[0.0, 0.0], [5.0, 100.0]])
                        .color(t.muted)
                        .width(1.5)
                        .style(LineStyle::Dashed { length: 6.0 }),
                );
                p.line(line(self.used_pts.clone()).color(tone_colour).width(2.0));
                if let Some(last) = self.used_pts.last().copied() {
                    p.points(
                        Points::new("", vec![last])
                            .shape(MarkerShape::Circle)
                            .radius(4.0)
                            .filled(true)
                            .color(tone_colour),
                    );
                    let (label_x, anchor) = if last[0] > 4.3 {
                        (last[0] - 0.1, Align2::RIGHT_BOTTOM)
                    } else {
                        (last[0] + 0.1, Align2::LEFT_BOTTOM)
                    };
                    p.text(
                        Text::new(
                            "",
                            PlotPoint::new(label_x, (last[1] + 2.0).min(98.0)),
                            RichText::new(format!("{:.0} %", whole_non_neg(self.used)))
                                .font(semibold(SMALL))
                                .color(tone_colour),
                        )
                        .anchor(anchor)
                        .allow_hover(false),
                    );
                }
                p.text(
                    Text::new(
                        "",
                        PlotPoint::new(0.15, 92.0),
                        RichText::new(format!("Resets {}", self.reset_hm))
                            .font(regular(SMALL))
                            .color(t.faint),
                    )
                    .anchor(Align2::LEFT_CENTER)
                    .allow_hover(false),
                );
                let at = p.response().hover_pos().map(|pos| p.plot_from_screen(pos));
                if let Some(at) = at.filter(|at| (0.0..=5.0).contains(&at.x)) {
                    p.vline(VLine::new("", at.x).color(t.faint).width(1.0));
                }
                at
            });
        ui.visuals_mut().override_text_color = None;
        let rect = shown.response.rect;
        crate::parts::record(ui, "FIVE HOUR CHART", rect, rect);
        if let Some(at) = shown.inner.filter(|at| (0.0..=5.0).contains(&at.x)) {
            shown
                .response
                .on_hover_ui_at_pointer(|ui| self.hover(ui, at.x));
        }
        ui.label(RichText::new(self.summary()).color(t.muted));
    }

    fn hover(&self, ui: &mut Ui, x: f64) {
        let t = theme::tokens(ui.ctx());
        let ms = self.start_ms + Whole::of(x * HOUR_MS.to_f64().unwrap_or(0.0));
        let pace = (x / 5.0 * 100.0).clamp(0.0, 100.0);
        ui.label(
            RichText::new(hm(ms, &TimeZone::system()))
                .font(semibold(SMALL))
                .color(t.text),
        );
        egui::Grid::new("five hour hover")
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
                if x <= self.now_h + EPS {
                    let used = Paths(&self.used_pts).height_at(x);
                    ui.label(
                        RichText::new("5h used")
                            .font(regular(SMALL))
                            .color(self.pace_tone().colour(t)),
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
