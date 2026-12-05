use super::HOUR;
use crate::clock::Clock;
use crate::whole::Whole;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;

pub const DAY_SECS: f64 = 86400.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub at0: i64,
    pub y0: f64,
    pub per_sec: f64,
    pub end: Option<i64>,
}

impl Line {
    pub fn at(&self, at: i64) -> f64 {
        (self.y0 + self.per_sec * Track::secs(at - self.at0)).min(100.0)
    }

    pub fn climb(&self, at: i64) -> f64 {
        (self.at(at) - self.y0).max(0.0)
    }

    pub fn week(used: f64, now: i64, reset: i64) -> Line {
        let left = Track::secs(reset - now);
        Line {
            at0: now,
            y0: used,
            per_sec: if left > 0.0 {
                (100.0 - used).max(0.0) / left
            } else {
                0.0
            },
            end: Some(reset),
        }
    }

    pub fn per_day(&self) -> f64 {
        self.per_sec * DAY_SECS
    }

    pub fn day_start(at: i64, reset: i64, tz: &TimeZone) -> i64 {
        Clock::day_start(at, reset, tz).unwrap_or(at)
    }

    pub fn next_day(day: i64, reset: i64, tz: &TimeZone) -> i64 {
        Line::day_start(day + 36 * HOUR, reset, tz)
    }
}

pub struct Track;

impl Track {
    pub fn secs(ms: i64) -> f64 {
        ms.to_f64().unwrap_or_default() / 1000.0
    }

    pub fn ms_of(secs: f64) -> i64 {
        Whole::of((secs * 1000.0).round())
    }

    pub fn calendar(at0: i64, reset: i64, at: i64) -> f64 {
        Track::secs(at - at0) / Track::secs(reset - at0) * 100.0
    }

    pub fn first(test: impl Fn(i64) -> bool, lo: i64, hi: i64) -> Option<i64> {
        if !test(hi) {
            return None;
        }
        let (mut low, mut high) = (0.0, Track::secs(hi - lo));
        while high - low > 0.01 {
            let mid = f64::midpoint(low, high);
            if test(lo + Track::ms_of(mid)) {
                high = mid;
            } else {
                low = mid;
            }
        }
        Some(lo + Track::ms_of(high))
    }
}

#[cfg(test)]
#[path = "tests/lines.rs"]
mod tests;
