use crate::clock::Clock;
use crate::curve::WEEK_MS;
use crate::gate::{pace_ms, At};
use crate::paths::Paths;
use crate::reader::usage::Usage;
use crate::whole::Whole;
use eframe::egui::{RichText, Ui};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use prw_types::usagesums::UsageSums;
use prw_ui::fivehourchart::{FiveHourChart, FiveHourPlot};
use prw_ui::theme::{self, semibold, Tone, BODY};
use prw_ui::weekchart::WindowLimit;

const FIVE_HOURS_MS: i64 = 5 * 3600 * 1000;
const HOUR_MS: i64 = 3600 * 1000;
const DAY_MS: i64 = 24 * 3600 * 1000;
const EPS: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayClip {
    pub x0: f64,
    pub x1: f64,
    pub left_in: bool,
    pub right_in: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DayLadder {
    pub points: Vec<At>,
    pub label: String,
}

struct WinSpan {
    x_start: f64,
    x_end: f64,
    y_start: f64,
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
    UsageSums::climb(path, a, b)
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
        FiveHourChart::pace_tone(self.used, self.pace_now)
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

    pub fn cap_5h(u: &Usage) -> Option<f64> {
        if u.line().is_none_or(|l| l.no_window) {
            return None;
        }
        let win = u.window_unit.filter(|v| *v > 0.0)?;
        let week = u.week_unit.filter(|v| *v > 0.0)?;
        Some(100.0 * win / week)
    }

    fn win_span(&self, u: &Usage, tz: &TimeZone) -> Option<WinSpan> {
        let s = u.series()?;
        let week_start = Clock::iso(&s.start, tz)?;
        let x_start = (self.start_ms - week_start).to_f64()? / WEEK_MS * 100.0;
        let x_end = (self.end_ms - week_start).to_f64()? / WEEK_MS * 100.0;
        let y_start = if x_start <= 0.0 {
            0.0
        } else if s.points.is_empty() {
            u.used()?
        } else {
            Paths(&s.points).height_at(x_start)
        };
        Some(WinSpan {
            x_start,
            x_end,
            y_start,
        })
    }

    pub fn week_limit(&self, u: &Usage, tz: &TimeZone) -> Option<WindowLimit> {
        let cap = Self::cap_5h(u)?;
        let span = self.win_span(u, tz)?;
        let x0 = span.x_start.clamp(0.0, 100.0);
        let x1 = span.x_end.clamp(0.0, 100.0);
        if x1 <= x0 {
            return None;
        }
        let y = (span.y_start + cap).min(100.0);
        Some(WindowLimit {
            x0,
            x1,
            y,
            label: format!("5h limit \u{b7} {:.0} %", y.round()),
        })
    }

    pub fn day_ladder(
        &self,
        u: &Usage,
        tz: &TimeZone,
        day_start_ms: i64,
        day_from: f64,
        day_to: f64,
        base: f64,
    ) -> Option<DayLadder> {
        let cap = Self::cap_5h(u)?;
        let clip = self.day_clip(day_start_ms, day_from, day_to)?;
        let span = self.win_span(u, tz)?;
        let day_end_ms = day_start_ms + DAY_MS;
        let day_ms_f = DAY_MS.to_f64()?;
        let to_x = |ms: i64| {
            day_from + (ms - day_start_ms).to_f64().unwrap_or(0.0) / day_ms_f * (day_to - day_from)
        };
        let y0_week = (span.y_start + cap).min(100.0);
        let y0_day = y0_week - base;
        let mut points = vec![[clip.x0, y0_day], [clip.x1, y0_day]];
        let mut t = self.end_ms;
        let mut y_week = y0_week;
        while t < day_end_ms {
            let next_t = (t + FIVE_HOURS_MS).min(day_end_ms);
            let next_y = (y_week + cap).min(100.0);
            points.push([to_x(t), next_y - base]);
            points.push([to_x(next_t), next_y - base]);
            t = next_t;
            y_week = next_y;
        }
        Some(DayLadder {
            points,
            label: format!("5h limit \u{b7} {:.0} %", y0_week.round()),
        })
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
        let id = format!("five-hour-chart-{}", self.start_ms);
        let summary = self.summary();
        let plot = FiveHourPlot {
            id: &id,
            start_ms: self.start_ms,
            now_h: self.now_h,
            used: self.used,
            pace_now: self.pace_now,
            reset_hm: &self.reset_hm,
            ticks: &self.ticks,
            used_pts: &self.used_pts,
            builds_pts: &self.builds_pts,
            prwatch_pts: &self.prwatch_pts,
            has_split: self.has_split,
            summary: &summary,
        };
        let response = FiveHourChart::show(ui, &plot);
        let rect = response.rect;
        crate::parts::record(ui, "FIVE HOUR CHART", rect, rect);
    }
}
