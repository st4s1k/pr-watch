use crate::clock::Clock;
use jiff::tz::TimeZone;

const WEEK_SECS: f64 = 7.0 * 24.0 * 3600.0;

pub fn anchor(
    (from, to, now): (i64, i64, i64),
    tz: &TimeZone,
    points: &[[f64; 2]],
) -> Option<[f64; 2]> {
    let day = Clock::day_start(now * 1000, to * 1000, tz)? / 1000;
    let x0 = (day - from) as f64 / WEEK_SECS * 100.0;
    let y0 = points
        .iter()
        .rev()
        .find(|p| p[0] <= x0)
        .or(points.first())?[1];
    Some([x0, y0])
}

#[cfg(test)]
#[path = "tests/followline.rs"]
mod tests;
