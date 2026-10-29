// The builds' curve on the week chart: the twin of devboard/hooks/curve.ts, only the part the chart's numbers use.
// x in % of the week's time, y in % of the week used; `from` is where the pace line starts (0, or a refill).
use crate::clock;
use jiff::tz::TimeZone;
use serde_json::Value;

pub const WEEK_MS: f64 = 168.0 * 3600.0 * 1000.0;

// Each number before gate.json has one (devboard/hooks/reader/gatemode.ts DEFAULTS)
pub const START: f64 = 5.0;
pub const UNDER: f64 = 5.0;
pub const CORNER: f64 = 1.0;
pub const FREE_DAY: f64 = 5.0;
pub const FREE_HOUR: f64 = 17.0;
pub const KEEP_DAY: f64 = 8.0;
pub const RATE: f64 = 5.0;
pub const DAY_END: f64 = 18.0;

/// The curve's numbers: the builds' start (% a day), their line under the calendar (%), the corner (%), the free day
/// (1 Monday to 7 Sunday) and hour
#[derive(Clone, Copy)]
pub struct Shape {
    pub start: f64,
    pub under: f64,
    pub corner: f64,
    pub free_day: f64,
    pub free_hour: f64,
}

pub fn shape_of(u: &Value) -> Shape {
    let n = |key: &str, or: f64| u[key].as_f64().unwrap_or(or);
    Shape {
        start: n("gate_start", START),
        under: n("gate_under", UNDER),
        corner: n("gate_corner", CORNER),
        free_day: n("gate_free_day", FREE_DAY),
        free_hour: n("gate_free_hour", FREE_HOUR),
    }
}

/// The larger of a and b with a rounded corner of roundness r (the plain max for r of 0 or less)
fn softmax(a: f64, b: f64, r: f64) -> f64 {
    if r <= 0.0 {
        return a.max(b);
    }
    let m = a.max(b); // taken out first: exp() cannot overflow
    m + r * (((a - m) / r).exp() + ((b - m) / r).exp()).ln()
}

/// The calendar at x, % of the span from `from` to the reset
fn cal_at(from: f64, x: f64) -> f64 {
    (x - from) / (100.0 - from) * 100.0
}

/// The builds' line at x: 100 from `free` (none: never), else the corner of the climb at `start` a day and the calendar
/// less `under`
pub fn builds_y(sh: &Shape, from: f64, x: f64, free: Option<f64>) -> f64 {
    if free.is_some_and(|f| x >= f) {
        return 100.0;
    }
    softmax(
        sh.start * 7.0 * (x - from) / 100.0,
        cal_at(from, x) - sh.under,
        sh.corner,
    ) // 7 days in the week's 100 %
}

/// The latest moment before `to` (ms) at the free hour of the free day, this Mac's time, in ms
fn free_ms(sh: &Shape, to: i64, tz: &TimeZone) -> Option<i64> {
    let dow = i64::from(clock::weekday(to, tz)?);
    let back = ((if dow == 0 { 7 } else { dow }) - sh.free_day as i64 + 7) % 7;
    let day = clock::date_of(to, tz)?;
    let secs = sh.free_hour as i64 * 3600;
    let at = clock::at(day, -back, secs, tz)?;
    if at >= to {
        clock::at(day, -back - 7, secs, tz)
    } else {
        Some(at)
    }
}

/// Where the builds are free, x in % of the week, for a week that ends at `to` (ms)
pub fn free_x(sh: &Shape, to: i64, tz: &TimeZone) -> Option<f64> {
    Some((free_ms(sh, to, tz)? as f64 - (to as f64 - WEEK_MS)) / WEEK_MS * 100.0)
}

/// The first x from `lo` to `hi` where `test` is true, found by steps of 0.1 and then halving the step it turned in, to a
/// billionth; none when it is true nowhere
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
            return Some((high * 1e9).round() / 1e9); // to a billionth: 75, not 75.00000000000001
        }
    }
    None
}
