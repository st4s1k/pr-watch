use crate::clock::Clock;
use crate::reader::gaterule::Gate;
use crate::whole::Whole;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;

pub const WEEK_MS: f64 = 168.0 * 3600.0 * 1000.0;
pub const HOUR: f64 = 100.0 / 168.0;

pub const DAY_END: f64 = 18.0;

#[derive(Clone, Copy)]
pub struct Shape {
    pub start: f64,
    pub under: f64,
    pub pause_start: f64,
    pub corner: f64,
    pub free_day: f64,
    pub free_hour: f64,
    pub points: f64,
}

pub fn shape_of(g: &Gate) -> Shape {
    Shape {
        start: g.start,
        under: g.under,
        pause_start: g.pause_start,
        corner: g.corner,
        free_day: g.free_day,
        free_hour: g.free_hour,
        points: g.points,
    }
}

pub(crate) fn softmax(a: f64, b: f64, r: f64) -> f64 {
    if r <= 0.0 {
        return a.max(b);
    }
    let m = a.max(b);
    m + r * (((a - m) / r).exp() + ((b - m) / r).exp()).ln()
}

pub(crate) fn softmin(a: f64, b: f64, r: f64) -> f64 {
    -softmax(-a, -b, r)
}

pub fn cal_at(from: f64, x: f64) -> f64 {
    (x - from) / (100.0 - from) * 100.0
}

pub fn pause_cal(sh: &Shape, cal: f64, drop: f64) -> f64 {
    (softmin(sh.pause_start * cal, cal + sh.points, sh.corner) - drop).max(0.0)
}

pub fn pause_y(sh: &Shape, from: f64, x: f64, drop: f64) -> f64 {
    pause_cal(sh, cal_at(from, x), drop)
}

pub fn builds_y(sh: &Shape, from: f64, x: f64, free: Option<f64>) -> f64 {
    if free.is_some_and(|f| x >= f) {
        return 100.0;
    }
    softmax(
        sh.start * 7.0 * (x - from) / 100.0,
        cal_at(from, x) - sh.under,
        sh.corner,
    )
}

pub(crate) fn free_ms(sh: &Shape, to: i64, tz: &TimeZone) -> Option<i64> {
    let dow = i64::from(Clock::weekday(to, tz)?);
    let back = ((if dow == 0 { 7 } else { dow }) - Whole::of(sh.free_day) + 7) % 7;
    let day = Clock::date_of(to, tz)?;
    let secs = Whole::of(sh.free_hour) * 3600;
    let at = Clock::at(day, -back, secs, tz)?;
    if at >= to {
        Clock::at(day, -back - 7, secs, tz)
    } else {
        Some(at)
    }
}

pub fn free_x(sh: &Shape, to: i64, tz: &TimeZone) -> Option<f64> {
    Some((free_ms(sh, to, tz)?.to_f64()? - (to.to_f64()? - WEEK_MS)) / WEEK_MS * 100.0)
}

pub fn first_x(test: impl Fn(f64) -> bool, lo: f64, hi: f64) -> Option<f64> {
    if test(lo) {
        return Some(lo);
    }
    let mut x = lo;
    while x < hi {
        let a = x;
        x = hi.min(x + 0.1);
        if test(x) {
            let (mut low, mut high) = (a, x);
            while high - low > 1e-12 {
                let mid = (low + high) / 2.0;
                if test(mid) {
                    high = mid;
                } else {
                    low = mid;
                }
            }
            return Some((high * 1e9).round() / 1e9);
        }
    }
    None
}
