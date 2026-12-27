use num_traits::ToPrimitive;
use prw_types::clock::{self, DAY};
use prw_types::quotaseries::QuotaSeries;
use prw_types::whole::Whole;
use serde_json::Value;

use crate::series::Snap;

const CORNER: f64 = 1.0;
const HEAD_START: f64 = 100.0 / 7.0;
const HOURS_A_GAP: f64 = 8.0;
const WORKDAY_END_SECS: i64 = 18 * 3600;
pub const LAST_HOURS: u32 = 12;
pub const WEEK_HOURS: f64 = 168.0;
pub const WEEK_SECS: f64 = 7.0 * 86_400.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Whole,
    Workdays,
    Calendar,
}

impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Mode::Whole => "whole",
            Mode::Workdays => "workdays",
            Mode::Calendar => "calendar",
        }
    }

    pub fn of(word: &str) -> Option<Mode> {
        let trimmed = word.trim();
        if trimmed.eq_ignore_ascii_case("whole") {
            Some(Mode::Whole)
        } else if ["workdays", "share"]
            .iter()
            .any(|name| trimmed.eq_ignore_ascii_case(name))
        {
            Some(Mode::Workdays)
        } else if ["calendar", "line", "budget", "rate", "auto", "auto-daily"]
            .iter()
            .any(|name| trimmed.eq_ignore_ascii_case(name))
        {
            Some(Mode::Calendar)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Limits {
    pub mode: Mode,
    pub follow_line: bool,
    pub points: f64,
    pub keep_day: f64,
    pub pause_start: f64,
    pub corner: f64,
    pub spend: f64,
    pub spend_at: Option<i64>,
    pub spend_end: Option<i64>,
    pub week: Option<f64>,
    pub window: Option<f64>,
    pub stop_week: Option<f64>,
    pub stop_window: Option<f64>,
    pub resume: bool,
    pub gap: Option<f64>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            mode: Mode::Whole,
            follow_line: false,
            points: 0.0,
            keep_day: 8.0,
            pause_start: prw_answers::usage::UsageLimits::DEFAULT_PAUSE_START,
            corner: prw_answers::usage::UsageLimits::DEFAULT_CORNER,
            spend: 0.0,
            spend_at: None,
            spend_end: None,
            week: None,
            window: None,
            stop_week: None,
            stop_window: None,
            resume: false,
            gap: None,
        }
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

fn integer(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

impl Limits {
    pub const SLOPE_SECS: i64 = 12 * 3600;
    pub const DEFAULT_PACE_GAP: f64 = prw_answers::usage::UsageLimits::DEFAULT_GAP;

    pub fn of(usage: &Value) -> Limits {
        let def = Limits::default();
        Limits {
            mode: usage["mode"]
                .as_str()
                .and_then(Mode::of)
                .unwrap_or(def.mode),
            follow_line: usage["follow_line"] == Value::Bool(true),
            points: number(&usage["points"]).unwrap_or(def.points),
            keep_day: number(&usage["keep_day"]).unwrap_or(def.keep_day),
            pause_start: number(&usage["pause_start"]).unwrap_or(def.pause_start),
            corner: number(&usage["corner"]).unwrap_or(def.corner),
            spend: number(&usage["spend"]).unwrap_or(def.spend),
            spend_at: integer(&usage["spend_at"]),
            spend_end: integer(&usage["spend_end"]),
            week: number(&usage["week"]),
            window: number(&usage["window"]),
            stop_week: number(&usage["stop_week"]),
            stop_window: number(&usage["stop_window"]),
            resume: usage["resume"] == Value::Bool(true),
            gap: number(&usage["gap"]),
        }
    }

    pub fn positive_gap(&self) -> Option<f64> {
        self.gap.filter(|gap| *gap > 0.0)
    }

    pub fn gap_for(&self, budget: f64) -> f64 {
        self.positive_gap().unwrap_or_else(|| default_gap(budget))
    }

    pub fn pace_gap(&self) -> f64 {
        self.gap
            .filter(|gap| *gap >= 0.0)
            .unwrap_or(Self::DEFAULT_PACE_GAP)
    }

    pub fn softmin_of(a: f64, b: f64, roundness: f64) -> f64 {
        if roundness <= 0.0 {
            return a.min(b);
        }
        softmin(a, b, roundness)
    }

    pub fn spend_now(&self, now: i64) -> f64 {
        if self.spend <= 0.0 {
            return 0.0;
        }
        let Some(end) = self.spend_end.or(self.spend_at) else {
            return self.spend;
        };
        if now <= end {
            return self.spend;
        }
        let elapsed = now - end;
        if elapsed >= Self::SLOPE_SECS {
            return 0.0;
        }
        let frac = elapsed.to_f64().unwrap_or_default() / Self::SLOPE_SECS.to_f64().unwrap_or(1.0);
        self.spend * (1.0 - frac)
    }

    pub fn effective_points(&self, now: i64) -> f64 {
        if self.mode == Mode::Calendar && !self.follow_line {
            self.points + self.spend_now(now)
        } else {
            self.points
        }
    }

    pub fn pause_cal(&self, cal: f64, now: i64, follow_anchor: Option<[f64; 2]>, drop: f64) -> f64 {
        let cal = cal.clamp(0.0, 100.0);
        if self.follow_line {
            if let Some([x0, y0]) = follow_anchor {
                let cal = cal.max(x0);
                let line = if x0 >= 100.0 {
                    y0
                } else {
                    (y0 + (100.0 - y0).max(0.0) * (cal - x0) / (100.0 - x0)).min(100.0)
                };
                return (line - drop).clamp(0.0, 100.0);
            }
        }
        let top = Self::softmin_of(
            self.pause_start * cal,
            cal + self.effective_points(now),
            self.corner,
        );
        (top - drop).clamp(0.0, 100.0)
    }

    pub fn workdays_left(now: i64, reset: i64) -> f64 {
        if reset <= now {
            return 0.0;
        }
        let local_now = now + clock::local_offset(now);
        let local_reset = reset + clock::local_offset(reset);
        let secs = local_now.rem_euclid(DAY);
        let mut day = local_now.div_euclid(DAY) + i64::from(secs >= WORKDAY_END_SECS);
        let mut count = 0usize;
        while day * DAY + WORKDAY_END_SECS <= local_reset {
            if (day + 3).rem_euclid(7) < 5 {
                count += 1;
            }
            day += 1;
        }
        count.to_f64().unwrap_or_default()
    }

    pub fn workdays_kept(&self, now: i64, reset: i64) -> f64 {
        (Self::workdays_left(now, reset) * self.keep_day.max(0.0)).clamp(0.0, 100.0)
    }

    pub fn workday_cap(&self, now: i64, reset: i64) -> f64 {
        (100.0 - self.workdays_kept(now, reset)).max(0.0)
    }

    pub fn until_pause(
        &self,
        start: i64,
        reset: i64,
        need: f64,
        now: i64,
        follow_anchor: Option<[f64; 2]>,
        drop: f64,
    ) -> i64 {
        let free_at = reset - i64::from(LAST_HOURS) * 3600;
        let lo = now.max(start);
        if lo >= free_at {
            return lo;
        }
        first(
            |at| self.pause_cal(calendar_pct(start, reset, at), at, follow_anchor, drop) >= need,
            lo,
            reset,
        )
        .unwrap_or(reset)
        .min(free_at)
    }

    pub fn until_workday_room(&self, now: i64, reset: i64, need: f64) -> i64 {
        let free_at = reset - i64::from(LAST_HOURS) * 3600;
        if now >= free_at {
            return now;
        }
        first(|at| self.workday_cap(at, reset) >= need, now, reset)
            .unwrap_or(reset)
            .min(free_at)
    }
}

fn softmin(a: f64, b: f64, roundness: f64) -> f64 {
    let top = (-a).max(-b);
    -(top + roundness * (((-a - top) / roundness).exp() + ((-b - top) / roundness).exp()).ln())
}

pub fn calendar_pct(start: i64, reset: i64, at: i64) -> f64 {
    let span = (reset - start).max(1).to_f64().unwrap_or(WEEK_SECS);
    ((at - start).to_f64().unwrap_or_default() / span * 100.0).clamp(0.0, 100.0)
}

pub fn follow_anchor(start: i64, reset: i64, now: i64, snaps: &[Snap], used: f64) -> [f64; 2] {
    let offset = clock::local_offset(now);
    let midnight = (now + offset).div_euclid(DAY) * DAY - offset;
    let mut peak = 0.0_f64;
    let mut post_midnight_fall: Option<&Snap> = None;
    for snap in snaps {
        if snap.at < start || snap.at > now {
            continue;
        }
        if QuotaSeries::fell(peak, snap.total) {
            peak = snap.total;
            if snap.at >= midnight {
                post_midnight_fall = Some(snap);
            }
        } else if snap.total > peak {
            peak = snap.total;
        }
    }
    let chosen = post_midnight_fall.or_else(|| {
        snaps
            .iter()
            .rev()
            .find(|s| s.at >= start && s.at <= midnight)
            .or_else(|| {
                snaps
                    .iter()
                    .find(|s| s.at >= start && s.at >= midnight && s.at <= now)
            })
    });
    match chosen {
        Some(s) if !QuotaSeries::fell(s.total, used) => [calendar_pct(start, reset, s.at), s.total],
        _ => [calendar_pct(start, reset, now), used],
    }
}

pub fn line_at(budget: f64, cal: f64) -> f64 {
    let cal = cal.clamp(0.0, 100.0);
    budget / 100.0 * softmin(2.0 * cal, cal + HEAD_START, CORNER).clamp(0.0, 100.0)
}

pub fn budget_at(budget: f64, start: i64, reset: i64, at: i64) -> f64 {
    line_at(budget, calendar_pct(start, reset, at))
}

pub fn default_gap(budget: f64) -> f64 {
    (budget * HOURS_A_GAP / WEEK_HOURS * 10.0).round() / 10.0
}

pub fn fits(use_: f64, running: f64, one: f64, line: f64) -> bool {
    use_ + running + one <= line
}

fn first(test: impl Fn(i64) -> bool, low: i64, high: i64) -> Option<i64> {
    if !test(high) {
        return None;
    }
    let (mut near, mut far) = (0.0_f64, (high - low).to_f64().unwrap_or_default());
    while far - near > 0.01 {
        let mid = f64::midpoint(near, far);
        if test(low + Whole::of(mid)) {
            far = mid;
        } else {
            near = mid;
        }
    }
    Some(low + Whole::of(far.ceil()))
}

#[cfg(test)]
#[path = "tests/limits.rs"]
mod tests;
