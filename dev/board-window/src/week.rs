use crate::clock::Clock;
use crate::curve::WEEK_MS;
use crate::whole::Whole;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::ToSpan;
use num_traits::ToPrimitive;

const WEEK_MIN: f64 = 7.0 * 24.0 * 60.0;
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const START_HOUR: f64 = 7.0;

pub struct WeekAxis;

impl WeekAxis {
    pub fn when(x: f64) -> String {
        let at = x.clamp(0.0, 100.0) / 100.0 * WEEK_MIN + START_HOUR * 60.0;
        let day = Whole::count((at / (24.0 * 60.0)).floor()) % 7;
        let min = Whole::of(at.rem_euclid(24.0 * 60.0).round());
        format!("{} {:02}:{:02}", DAYS[day], min / 60, min % 60)
    }

    pub fn days() -> Vec<(f64, &'static str)> {
        (1..7)
            .map(|d| {
                (
                    (d.to_f64().unwrap_or_default() * 24.0 - START_HOUR) * 60.0 / WEEK_MIN * 100.0,
                    DAYS[d],
                )
            })
            .collect()
    }

    pub fn x_at(ms: f64, start: &str) -> Option<f64> {
        let from = Clock::iso(start, &TimeZone::system())?.to_f64()?;
        Some((ms - from) / WEEK_MS * 100.0)
    }

    pub fn hour(n: usize) -> String {
        format!("{:02}", (Whole::count(START_HOUR) + n) % 24)
    }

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
