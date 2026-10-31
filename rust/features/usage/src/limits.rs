//! The Usage tab's limits as pure numbers (nothing read, nothing written): the week budget's line over the week, what a
//! pass needs, and when the line has room for it. Percents are of the whole week unless said. The line is the
//! maintainer's 2026-10-20 curve: from 0, at twice the calendar's pace, into one day's head start, with a rounded corner.
use serde_json::Value;

/// Roundness of the line's turn, in % of the week.
const CORNER: f64 = 1.0;
/// One day of the week, in % of it.
const HEAD_START: f64 = 100.0 / 7.0;
/// The default gap: what the line climbs in about 8 hours.
const HOURS_A_GAP: f64 = 8.0;
const WEEK_HOURS: f64 = 168.0;

/// config.json's `usage` block, its numbers as numbers (the page saves a limit it picked from a list as text, "20").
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

pub fn settings(usage: &Value) -> Limits {
    Limits {
        week: number(&usage["week"]),
        window: number(&usage["window"]),
        stop_week: number(&usage["stop_week"]),
        stop_window: number(&usage["stop_window"]),
        resume: usage["resume"] == Value::Bool(true),
        gap: number(&usage["gap"]),
    }
}

/// The smaller of a and b with a rounded corner.
fn softmin(a: f64, b: f64, roundness: f64) -> f64 {
    let top = (-a).max(-b); // taken out first: exp() cannot overflow
    -(top + roundness * (((-a - top) / roundness).exp() + ((-b - top) / roundness).exp()).ln())
}

/// Where `at` is in the week from `start` to `reset`, in %.
fn calendar(start: i64, reset: i64, at: i64) -> f64 {
    (at - start) as f64 / (reset - start) as f64 * 100.0
}

/// The budget line where the calendar is at `cal` % of the week, in % of the week: `budget` % of it, spread over it.
pub fn line_at(budget: f64, cal: f64) -> f64 {
    let cal = cal.clamp(0.0, 100.0);
    budget / 100.0 * softmin(2.0 * cal, cal + HEAD_START, CORNER).clamp(0.0, 100.0)
}

/// The budget line at `at`.
pub fn budget_at(budget: f64, start: i64, reset: i64, at: i64) -> f64 {
    line_at(budget, calendar(start, reset, at))
}

/// The resume row's gap under the line when none is set: the line's climb in about 8 hours, to 0.1 (1.0 at 20 %).
pub fn default_gap(budget: f64) -> f64 {
    (budget * HOURS_A_GAP / WEEK_HOURS * 10.0).round() / 10.0
}

/// True when PR Watch's use so far, what the running passes still cost and one more pass stay under `line`.
pub fn fits(use_: f64, running: f64, one: f64, line: f64) -> bool {
    use_ + running + one <= line
}

/// The first moment from `low` to `high` where the rising `test` is true, to a hundredth of a second; None when it is
/// not true at `high`.
fn first(test: impl Fn(i64) -> bool, low: i64, high: i64) -> Option<i64> {
    if !test(high) {
        return None;
    }
    let (mut near, mut far) = (0.0_f64, (high - low) as f64);
    while far - near > 0.01 {
        let mid = (near + far) / 2.0;
        if test(low + mid as i64) {
            far = mid;
        } else {
            near = mid;
        }
    }
    Some(low + far.ceil() as i64)
}

/// The first moment the budget line reaches `need` % of the week, else the reset.
pub fn until_line(budget: f64, start: i64, reset: i64, need: f64) -> i64 {
    first(
        |at| budget_at(budget, start, reset, at) >= need,
        start,
        reset,
    )
    .unwrap_or(reset)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEEK: i64 = 7 * 86_400;

    #[test]
    fn the_line_starts_at_nothing_and_ends_at_the_budget() {
        assert!(budget_at(20.0, 0, WEEK, 0).abs() < 0.001);
        assert!((budget_at(20.0, 0, WEEK, WEEK) - 20.0).abs() < 0.001);
        // twice the calendar's pace, at first: a tenth of the week is a fifth of the budget
        let early = budget_at(20.0, 0, WEEK, WEEK / 10);
        assert!((early - 4.0).abs() < 0.2, "{early}");
        // then one day's head start over the calendar
        let mid = budget_at(20.0, 0, WEEK, WEEK / 2);
        assert!(
            (mid - 20.0 * (50.0 + 100.0 / 7.0) / 100.0).abs() < 0.1,
            "{mid}"
        );
    }

    #[test]
    fn the_default_gap_is_the_climb_of_eight_hours() {
        assert_eq!(default_gap(20.0), 1.0);
        assert_eq!(default_gap(5.0), 0.2);
    }

    #[test]
    fn the_line_reaches_a_need_at_the_first_moment_it_can() {
        let at = until_line(20.0, 0, WEEK, 4.0);
        assert!((budget_at(20.0, 0, WEEK, at) - 4.0).abs() < 0.01);
        assert!(budget_at(20.0, 0, WEEK, at - 60) < 4.0);
        assert_eq!(until_line(20.0, 0, WEEK, 50.0), WEEK, "never: the reset");
    }

    #[test]
    fn a_limit_the_page_saved_as_text_is_a_number() {
        let found = settings(
            &serde_json::json!({"week": "20", "window": null, "stop_week": 90, "resume": true, "gap": "x"}),
        );
        assert_eq!(
            (found.week, found.window, found.stop_week),
            (Some(20.0), None, Some(90.0))
        );
        assert!(found.resume && found.gap.is_none());
    }
}
