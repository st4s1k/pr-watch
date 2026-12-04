use crate::curve::{first_x, pause_cal, pause_y, shape_in, WEEK_MS};
use crate::gate::{pace_ms, points_of, resume_of, resume_on, Pace, FREE_MS};
use crate::reader::usage::Usage;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;

pub struct PauseLine;

impl PauseLine {
    pub fn gap_of(u: &Usage) -> f64 {
        if !u.gate.follow_line {
            return points_of(u) - resume_of(u);
        }
        if resume_on(u) {
            u.gate.gap.max(0.0)
        } else {
            0.0
        }
    }

    fn drop_of(u: &Usage) -> f64 {
        if u.held.is_some() {
            Self::gap_of(u)
        } else {
            0.0
        }
    }

    pub fn at(u: &Usage, minutes: f64, tz: &TimeZone) -> Option<f64> {
        let sh = shape_in(u);
        let Some(l) = pace_ms(u, tz) else {
            return Some(pause_cal(&sh, u.line()?.calendar?, Self::drop_of(u)));
        };
        let at = l.now.to_f64()? + minutes * 60000.0;
        let from = l.x(l.from.to_f64()?);
        (at < l.to.to_f64()? - FREE_MS).then(|| pause_y(&sh, from, l.x(at), Self::drop_of(u)))
    }

    pub fn point(u: &Usage, cal: f64) -> f64 {
        pause_cal(&shape_in(u), cal, Self::drop_of(u))
    }

    pub fn mark(u: &Usage, cal: f64) -> f64 {
        (pause_cal(&shape_in(u), cal, 0.0) * 10.0).round() / 10.0
    }

    fn climbs(u: &Usage, l: &Pace, used: f64) -> Option<f64> {
        let (sh, from, drop) = (shape_in(u), l.x(l.from.to_f64()?), Self::gap_of(u));
        let x = first_x(|t| pause_y(&sh, from, t, drop) >= used, from, 100.0)?;
        Some(l.to.to_f64()? - WEEK_MS + x / 100.0 * WEEK_MS)
    }

    pub fn room_at(u: &Usage, used: f64, tz: &TimeZone) -> Option<f64> {
        let l = pace_ms(u, tz)?;
        let at = Self::climbs(u, &l, used)?;
        (at < l.to.to_f64()? - FREE_MS).then_some(at)
    }
}
