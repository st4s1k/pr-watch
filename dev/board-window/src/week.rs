// The week's time on the chart: x is the calendar's share of the week in % (0 at the week's start, Mon 07:00; 100 at
// its reset), as the read's series give it. Turns an x into "Thu 05:58" and a time with its offset into an x.

use crate::clock::Clock;
use crate::curve::WEEK_MS;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::ToSpan;

const WEEK_MIN: f64 = 7.0 * 24.0 * 60.0;
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const START_HOUR: f64 = 7.0; // the week starts Mon 07:00

/// The week as the chart's x axis
pub struct WeekAxis;

impl WeekAxis {
    /// "Thu 05:58" for an x
    pub fn when(x: f64) -> String {
        let at = x.clamp(0.0, 100.0) / 100.0 * WEEK_MIN + START_HOUR * 60.0;
        let day = (at / (24.0 * 60.0)).floor() as usize % 7;
        let min = at.rem_euclid(24.0 * 60.0).round() as i64;
        format!("{} {:02}:{:02}", DAYS[day], min / 60, min % 60)
    }

    /// The x where each day starts at midnight, with its name, the chart's axis
    pub fn days() -> Vec<(f64, &'static str)> {
        (1..7)
            .map(|d| {
                (
                    ((d as f64) * 24.0 - START_HOUR) * 60.0 / WEEK_MIN * 100.0,
                    DAYS[d],
                )
            })
            .collect()
    }

    /// The x of a moment in ms (the chart's numbers give the gate's times so): the week starts at `start`, an ISO time
    pub fn x_at(ms: f64, start: &str) -> Option<f64> {
        Some((ms - Clock::iso(start, &TimeZone::system())? as f64) / WEEK_MS * 100.0)
    }

    /// A day's hour as the Day view's axis says it, `n` hours after the day's first (the week's start hour): "07"
    pub fn hour(n: usize) -> String {
        format!("{:02}", (START_HOUR as usize + n) % 24)
    }

    /// "Wed 28 Oct": the date `d` days after the week's first day, "2026-10-26" (the pace line's start)
    pub fn date(first: &str, d: i64) -> String {
        let day = first
            .get(..10)
            .and_then(|f| f.parse::<Date>().ok())
            .unwrap_or(Date::constant(1970, 1, 1));
        day.checked_add(d.days()).map_or_else(
            |_| String::new(),
            |day| day.strftime("%a %-d %b").to_string(),
        )
    }
}

#[cfg(test)]
#[path = "tests/week.rs"]
mod tests;
