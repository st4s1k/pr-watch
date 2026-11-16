// The builds' own line and its gate (twin of usage/budget.ts and the lines of usage/curve.ts): the budget's line, the
// rate's and auto (daily)'s line of a day, auto's curve, where a line reaches a use, and what the gate does with them.
// Moments are ms, a span of seconds is a float (usage.ts counts µs). The pause line itself is crate::curve's.
use super::workday::Workday;
use super::HOUR;
use crate::clock::Clock;
use crate::curve::{free_ms, softmax, DAY_END};
use crate::reader::gaterule::{Gate, Mode};
use jiff::tz::TimeZone;

pub const DAY_SECS: f64 = 86400.0;

/// A course: [moment, % used] each
pub type Walk = Vec<(i64, f64)>;

/// A line: its start (`at0`) and use there (`y0`, % of the week), its slope (% a second), where it ends (none: at the reset)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub at0: i64,
    pub y0: f64,
    pub per_sec: f64,
    pub end: Option<i64>,
}

/// The builds' curve of auto: its start and reset, its slope at the start (% a second), % under the calendar, the corner,
/// and the moment the builds are free (none: never)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub at0: i64,
    pub reset: i64,
    pub per_sec: f64,
    pub under: f64,
    pub corner: f64,
    pub free: Option<i64>,
}

/// The builds' line: a straight one, or auto's curve
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    Line(Line),
    Curve(Curve),
}

/// A function from a moment to the builds' line there
pub type LineFor<'a> = Box<dyn Fn(i64) -> Track + 'a>;

/// A span of ms in seconds
pub fn secs(ms: i64) -> f64 {
    ms as f64 / 1000.0
}

/// Seconds as ms, to the nearest
pub fn ms_of(secs: f64) -> i64 {
    (secs * 1000.0).round() as i64
}

/// The calendar at `at`, % of the span from `at0` to `reset`
pub fn calendar(at0: i64, reset: i64, at: i64) -> f64 {
    secs(at - at0) / secs(reset - at0) * 100.0
}

/// The share of the week kept for your own work, %: workdays `keep_day` a work day left (at most 100), auto (daily) the
/// learned work day and weekend day the same way (`keep_day` before they are learned), share `keep`, auto none. `work`: your
/// learned days and usual end of day (none: not learned, 18:00)
pub fn kept(g: &Gate, mode: Mode, now: i64, reset: i64, work: Option<Workday>, tz: &TimeZone) -> f64 {
    let end = work.map_or(DAY_END, |k| k.end);
    match mode {
        Mode::Auto => 0.0,
        Mode::AutoDaily => {
            let (day, weekend) = work.map_or((g.keep_day, g.keep_day), |k| (k.day, k.weekend));
            Clock::kept_left(now, reset, end, day, Some(weekend), tz).unwrap_or(0.0)
        }
        Mode::Workdays => Clock::kept_left(now, reset, end, g.keep_day, None, tz).unwrap_or(0.0),
        _ => g.keep,
    }
}

/// Where a day starts: the latest moment up to `at` at the reset's hour and minute
pub fn day_start(at: i64, reset: i64, tz: &TimeZone) -> i64 {
    Clock::day_start(at, reset, tz).unwrap_or(at)
}

/// The next day's start after the day that starts at `day`: 23 to 25 h on
pub fn next_day(day: i64, reset: i64, tz: &TimeZone) -> i64 {
    day_start(day + 36 * HOUR, reset, tz)
}

/// A line from its start point at its slope, at `at`, at most 100
pub fn line_from(l: &Line, at: i64) -> f64 {
    (l.y0 + l.per_sec * secs(at - l.at0)).min(100.0)
}

/// The budget's line: 0 at `start`, `budget` at `reset`
pub fn budget_line(budget: f64, start: i64, reset: i64) -> Line {
    Line { at0: start, y0: 0.0, per_sec: budget / secs(reset - start), end: None }
}

/// The builds' own use at `at`, from their course: its last point up to then, 0 before
pub fn own_at(walk: &Walk, at: i64) -> f64 {
    walk.iter().take_while(|(moment, _)| *moment <= at).last().map_or(0.0, |p| p.1)
}

/// The rate's line: one line for the week, `rate_start` % at `start` and `rate` % a day on (the maintainer, 2026-11-10: b is
/// the start of the week, a is in % a day); `line_from` caps it at 100
pub fn rate_line(rate: f64, rate_start: f64, start: i64) -> Line {
    Line { at0: start, y0: rate_start, per_sec: rate / DAY_SECS, end: None }
}

/// Auto (daily)'s line for the day that holds `at`: from the builds' use at the day's start, up by what the week has left
/// then (`week_walk`) less the share kept for you (`work`'s days left), spread evenly to the reset
pub fn auto_line(g: &Gate, work: Option<Workday>, walk: &Walk, week_walk: &Walk, at: i64, reset: i64, tz: &TimeZone) -> Line {
    let day0 = day_start(at, reset, tz);
    let room = (100.0 - own_at(week_walk, day0) - kept(g, Mode::AutoDaily, day0, reset, work, tz)).max(0.0);
    let left = secs(reset - day0); // not over after the reset (a reading kept a few minutes past it)
    Line { at0: day0, y0: own_at(walk, day0), per_sec: if left > 0.0 { room / left } else { 0.0 }, end: Some(next_day(day0, reset, tz)) }
}

/// A function from a moment to the builds' line there: the budget's or the rate's one line, auto's curve, or auto
/// (daily)'s line of that moment's day (`week_walk` the week's course, `work` the learned days and end of day)
#[allow(clippy::too_many_arguments)]
pub fn line_maker<'a>(mode: Mode, g: &'a Gate, walk: &'a Walk, start: i64, reset: i64, week_walk: &'a Walk, work: Option<Workday>, tz: &'a TimeZone) -> LineFor<'a> {
    match mode {
        Mode::Rate => {
            let line = rate_line(g.rate, g.rate_start, start);
            Box::new(move |_| Track::Line(line))
        },
        Mode::Auto => {
            let free = free_ms(&crate::curve::shape_of(g), reset, tz);
            let curve = Curve { at0: start, reset, per_sec: g.start / DAY_SECS, under: g.under, corner: g.corner, free };
            Box::new(move |_| Track::Curve(curve))
        }
        Mode::AutoDaily => Box::new(move |at| Track::Line(auto_line(g, work, walk, week_walk, at, reset, tz))),
        _ => {
            let line = budget_line(g.budget, start, reset);
            Box::new(move |_| Track::Line(line))
        }
    }
}

/// The builds' curve at `at`, % of the week: 100 from the free moment, else the corner of the start's climb and the
/// calendar less `under`
pub fn curve_at(c: &Curve, at: i64) -> f64 {
    if c.free.is_some_and(|f| at >= f) {
        return 100.0;
    }
    softmax(c.per_sec * secs(at - c.at0), calendar(c.at0, c.reset, at) - c.under, c.corner)
}

/// A line or the curve at `at`, % of the week
pub fn line_at(t: &Track, at: i64) -> f64 {
    match t {
        Track::Line(l) => line_from(l, at),
        Track::Curve(c) => curve_at(c, at),
    }
}

/// The first moment from `lo` to `hi` where the rising `test` is true, to a hundredth of a second; none when it is not true
/// at `hi`
pub fn first(test: impl Fn(i64) -> bool, lo: i64, hi: i64) -> Option<i64> {
    if !test(hi) {
        return None;
    }
    let (mut low, mut high) = (0.0, secs(hi - lo));
    while high - low > 0.01 {
        let mid = (low + high) / 2.0;
        if test(lo + ms_of(mid)) {
            high = mid;
        } else {
            low = mid;
        }
    }
    Some(lo + ms_of(high))
}

/// When the line reaches `used` %: none when it never does (a slope of 0, or past the line's end); a use under its start
/// gives its start. The curve: its first moment there, up to where the builds are free
pub fn reaches(t: &Track, used: f64) -> Option<i64> {
    match t {
        Track::Curve(c) => {
            let free = c.free.filter(|f| *f > c.at0).unwrap_or(c.reset);
            first(|at| curve_at(c, at) >= used, c.at0, free)
        }
        Track::Line(l) => {
            if l.per_sec <= 0.0 {
                return None;
            }
            let at = l.at0 + ms_of((used - l.y0).max(0.0) / l.per_sec);
            l.end.filter(|end| at > *end).map_or(Some(at), |_| None)
        }
    }
}

/// What the gate does now with the builds' own line: the line now, the builds over it, the week would pass `top`, whether
/// they wait, the week's last 12 h, when the line reaches their use plus `need`, and where the last 12 h start
#[derive(Debug, PartialEq)]
pub struct BudgetGate {
    pub line: f64,
    pub over: bool,
    pub full: bool,
    pub waits: bool,
    pub free: bool,
    pub back: Option<i64>,
    pub opens: i64,
}

/// `own`: the builds' own use, `used`: the week's total, `need`: what the builds running still spend and this one's cost, all
/// in % of the week; `top`: where the week may go (100, auto (daily): less what is kept)
pub fn gate(own: f64, used: f64, t: &Track, now: i64, opens: i64, need: f64, top: f64) -> BudgetGate {
    let line = line_at(t, now);
    let free = now >= opens;
    let (over, full) = (own + need > line, used + need > top);
    let mut back = None;
    if over && !full {
        back = reaches(t, own + need);
        if let (None, Track::Line(l)) = (back, t) {
            if let Some(end) = l.end.filter(|_| l.per_sec > 0.0) {
                back = Some(end + ms_of(need / l.per_sec)); // a day ends: the next line starts at their use
            }
        }
    }
    BudgetGate { line, over, full, waits: (over || full) && !free, free, back: back.filter(|b| *b < opens), opens }
}

/// When the builds' wait now began, walking their course: a wait runs while they are over their line there (`line_for`: a
/// moment's line), none in the week's last 12 h; none when they are under it now
pub fn waited(walk: &Walk, line_for: &dyn Fn(i64) -> Track, opens: i64) -> Option<i64> {
    let mut since = None;
    for (at, y) in walk {
        if *at < opens && *y > line_at(&line_for(*at), *at) {
            since = since.or(Some(*at));
        } else {
            since = None;
        }
    }
    since
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rate_is_one_line_for_the_week() {
        let (start, reset) = (1_000_000, 1_000_000 + 7 * 86_400_000);
        let l = rate_line(5.0, 2.0, start);
        let at = |days: i64| line_from(&l, start + days * 86_400_000);
        assert_eq!((at(0), at(1), at(2)), (2.0, 7.0, 12.0));
        assert_eq!(line_from(&rate_line(60.0, 2.0, start), reset), 100.0); // capped
        // room unused on day 1 is still there on day 2: a use of 3 % by day 1 leaves 4 % at day 1, and 9 % at day 2
        let own = |days: i64, used: f64| at(days) - used;
        assert_eq!((own(1, 3.0), own(2, 3.0)), (4.0, 9.0));
        let t = Track::Line(l);
        assert!(!gate(3.0, 3.0, &t, start + 2 * 86_400_000, reset, 0.0, 100.0).over); // under the line at day 2
    }
}
