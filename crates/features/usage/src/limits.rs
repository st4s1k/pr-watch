use num_traits::ToPrimitive;
use prw_types::whole::Whole;
use serde_json::Value;

const CORNER: f64 = 1.0;
const HEAD_START: f64 = 100.0 / 7.0;
const HOURS_A_GAP: f64 = 8.0;
pub const LAST_HOURS: u32 = 12;
pub const WEEK_HOURS: f64 = 168.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limits {
    pub week: Option<f64>,
    pub window: Option<f64>,
    pub stop_week: Option<f64>,
    pub stop_window: Option<f64>,
    pub resume: bool,
    pub gap: Option<f64>,
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

impl Limits {
    pub fn of(usage: &Value) -> Limits {
        Limits {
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
}

fn softmin(a: f64, b: f64, roundness: f64) -> f64 {
    let top = (-a).max(-b);
    -(top + roundness * (((-a - top) / roundness).exp() + ((-b - top) / roundness).exp()).ln())
}

fn calendar(start: i64, reset: i64, at: i64) -> f64 {
    let seconds = |until: i64| (until - start).to_f64().unwrap_or_default();
    seconds(at) / seconds(reset) * 100.0
}

pub fn line_at(budget: f64, cal: f64) -> f64 {
    let cal = cal.clamp(0.0, 100.0);
    budget / 100.0 * softmin(2.0 * cal, cal + HEAD_START, CORNER).clamp(0.0, 100.0)
}

pub fn budget_at(budget: f64, start: i64, reset: i64, at: i64) -> f64 {
    line_at(budget, calendar(start, reset, at))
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

pub fn until_line(budget: f64, start: i64, reset: i64, need: f64) -> i64 {
    first(
        |at| budget_at(budget, start, reset, at) >= need,
        start,
        reset,
    )
    .unwrap_or(reset)
}

#[cfg(test)]
#[path = "tests/limits.rs"]
mod tests;
