use crate::clock::Clock;
use crate::cmds::usage::falls::Falls;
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
        let now_x = (self.now - self.from).to_f64()? / WEEK_SECS * 100.0;
        let mut peak = 0.0_f64;
        let mut fall = None;
        for &[x, y] in points {
            if x > now_x {
                break;
            }
            if Falls::fell(peak, y) {
                peak = y;
                if x >= x0 {
                    fall = Some([x, y]);
                }
            } else if y > peak {
                peak = y;
            }
        }
        if let Some(at) = fall {
            return Some(at);
        }
        let y0 = points
            .iter()
            .rev()
            .find(|p| p[0] <= x0)
            .or(points.first())?[1];
        Some([x0, y0])
    }
}
