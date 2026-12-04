use crate::clock::Clock;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;

const WEEK_SECS: f64 = 7.0 * 24.0 * 3600.0;

pub struct FollowLine {
    pub from: i64,
    pub to: i64,
    pub now: i64,
}

impl FollowLine {
    pub fn anchor(&self, tz: &TimeZone, points: &[[f64; 2]]) -> Option<[f64; 2]> {
        let day = Clock::day_start(self.now * 1000, self.to * 1000, tz)? / 1000;
        let x0 = (day - self.from).to_f64()? / WEEK_SECS * 100.0;
        let y0 = points
            .iter()
            .rev()
            .find(|p| p[0] <= x0)
            .or(points.first())?[1];
        Some([x0, y0])
    }
}

#[cfg(test)]
#[path = "tests/followline.rs"]
mod tests;
