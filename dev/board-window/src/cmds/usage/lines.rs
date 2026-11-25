// The builds' own line and its gate (twin of usage/budget.ts and the lines of usage/curve.ts): the budget's line, the
// rate's and auto (daily)'s line of a day, auto's curve, where a line reaches a use, and what the gate does with them.
// Moments are ms, a span of seconds is a float (usage.ts counts µs). The pause line itself is crate::curve's.
use super::workday::Workday;
use super::HOUR;
use crate::clock::Clock;
use crate::curve::{free_ms, softmax};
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

impl Line {
    /// A line from its start point at its slope, at `at`, at most 100
    pub fn at(&self, at: i64) -> f64 {
        (self.y0 + self.per_sec * Track::secs(at - self.at0)).min(100.0)
    }

    /// The budget's line: 0 at `start`, `budget` at `reset`
    pub fn budget(budget: f64, start: i64, reset: i64) -> Line {
        Line {
            at0: start,
            y0: 0.0,
            per_sec: budget / Track::secs(reset - start),
            end: None,
        }
    }

    /// The rate's line: one line for the week, `rate_start` % at `start` and `rate` % a day on (the maintainer, 2026-11-10: b is
    /// the start of the week, a is in % a day); `Line::at` caps it at 100
    pub fn rate(rate: f64, rate_start: f64, start: i64) -> Line {
        Line {
            at0: start,
            y0: rate_start,
            per_sec: rate / DAY_SECS,
            end: None,
        }
    }

    /// What the line climbs from its start to `at`, % of the week; 0 for a week over 100 %
    pub fn climb(&self, at: i64) -> f64 {
        (self.at(at) - self.y0).max(0.0)
    }

    /// The week's line: from the week used at `now` to 100 % at `reset`, drawn again at every read; no climb once the week is
    /// full or the reset is past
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

    /// The line's slope in % a day
    pub fn per_day(&self) -> f64 {
        self.per_sec * DAY_SECS
    }

    /// Where a day starts: the latest moment up to `at` at the reset's hour and minute
    pub fn day_start(at: i64, reset: i64, tz: &TimeZone) -> i64 {
        Clock::day_start(at, reset, tz).unwrap_or(at)
    }

    /// The next day's start after the day that starts at `day`: 23 to 25 h on
    pub fn next_day(day: i64, reset: i64, tz: &TimeZone) -> i64 {
        Line::day_start(day + 36 * HOUR, reset, tz)
    }

    /// The builds' own use at `at`, from their course: its last point up to then, 0 before
    pub fn own_at(walk: &Walk, at: i64) -> f64 {
        walk.iter()
            .take_while(|(moment, _)| *moment <= at)
            .last()
            .map_or(0.0, |p| p.1)
    }

    /// Auto (daily)'s line for the day that holds `at`: from the builds' use at the day's start, up by what the week has left
    /// then (`week_walk`) less the share kept for you (`work`'s days left), spread evenly to the reset
    pub fn auto(
        g: &Gate,
        work: Option<Workday>,
        walk: &Walk,
        week_walk: &Walk,
        at: i64,
        reset: i64,
        tz: &TimeZone,
    ) -> Line {
        let day0 = Line::day_start(at, reset, tz);
        let room = (100.0
            - Line::own_at(week_walk, day0)
            - Workday::kept(g, Mode::AutoDaily, day0, reset, work, tz))
        .max(0.0);
        let left = Track::secs(reset - day0); // not over after the reset (a reading kept a few minutes past it)
        Line {
            at0: day0,
            y0: Line::own_at(walk, day0),
            per_sec: if left > 0.0 { room / left } else { 0.0 },
            end: Some(Line::next_day(day0, reset, tz)),
        }
    }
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

impl Curve {
    /// The builds' curve at `at`, % of the week: 100 from the free moment, else the corner of the start's climb and the
    /// calendar less `under`
    pub fn at(&self, at: i64) -> f64 {
        if self.free.is_some_and(|f| at >= f) {
            return 100.0;
        }
        softmax(
            self.per_sec * Track::secs(at - self.at0),
            Track::calendar(self.at0, self.reset, at) - self.under,
            self.corner,
        )
    }
}

/// A function from a moment to the builds' line there
pub type LineFor<'a> = Box<dyn Fn(i64) -> Track + 'a>;

/// The builds' line: a straight one, or auto's curve
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    Line(Line),
    Curve(Curve),
}

impl Track {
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
        Track::secs(at - at0) / Track::secs(reset - at0) * 100.0
    }

    /// A function from a moment to the builds' line there: the budget's or the rate's one line, auto's curve, or auto
    /// (daily)'s line of that moment's day (`week_walk` the week's course, `work` the learned days and end of day)
    #[allow(clippy::too_many_arguments)]
    pub fn maker<'a>(
        mode: Mode,
        g: &'a Gate,
        walk: &'a Walk,
        start: i64,
        reset: i64,
        week_walk: &'a Walk,
        work: Option<Workday>,
        tz: &'a TimeZone,
    ) -> LineFor<'a> {
        match mode {
            Mode::Rate => {
                let line = Line::rate(g.rate, g.rate_start, start);
                Box::new(move |_| Track::Line(line))
            }
            Mode::Auto => {
                let free = free_ms(&crate::curve::shape_of(g), reset, tz);
                let curve = Curve {
                    at0: start,
                    reset,
                    per_sec: g.start / DAY_SECS,
                    under: g.under,
                    corner: g.corner,
                    free,
                };
                Box::new(move |_| Track::Curve(curve))
            }
            Mode::AutoDaily => {
                Box::new(move |at| Track::Line(Line::auto(g, work, walk, week_walk, at, reset, tz)))
            }
            _ => {
                let line = Line::budget(g.budget, start, reset);
                Box::new(move |_| Track::Line(line))
            }
        }
    }

    /// A line or the curve at `at`, % of the week
    pub fn at(&self, at: i64) -> f64 {
        match self {
            Track::Line(l) => l.at(at),
            Track::Curve(c) => c.at(at),
        }
    }

    /// The first moment from `lo` to `hi` where the rising `test` is true, to a hundredth of a second; none when it is not true
    /// at `hi`
    pub fn first(test: impl Fn(i64) -> bool, lo: i64, hi: i64) -> Option<i64> {
        if !test(hi) {
            return None;
        }
        let (mut low, mut high) = (0.0, Track::secs(hi - lo));
        while high - low > 0.01 {
            let mid = (low + high) / 2.0;
            if test(lo + Track::ms_of(mid)) {
                high = mid;
            } else {
                low = mid;
            }
        }
        Some(lo + Track::ms_of(high))
    }

    /// When the line reaches `used` %: none when it never does (a slope of 0, or past the line's end); a use under its start
    /// gives its start. The curve: its first moment there, up to where the builds are free
    pub fn reaches(&self, used: f64) -> Option<i64> {
        match self {
            Track::Curve(c) => {
                let free = c.free.filter(|f| *f > c.at0).unwrap_or(c.reset);
                Track::first(|at| c.at(at) >= used, c.at0, free)
            }
            Track::Line(l) => {
                if l.per_sec <= 0.0 {
                    return None;
                }
                let at = l.at0 + Track::ms_of((used - l.y0).max(0.0) / l.per_sec);
                l.end.filter(|end| at > *end).map_or(Some(at), |_| None)
            }
        }
    }

    /// What the gate does now with the builds' own line: `own`: the builds' own use, `used`: the week's total, `need`: what the
    /// builds running still spend and this one's cost, all in % of the week; `top`: where the week may go (100, auto (daily):
    /// less what is kept)
    pub fn gate(
        &self,
        own: f64,
        used: f64,
        now: i64,
        opens: i64,
        need: f64,
        top: f64,
    ) -> BudgetGate {
        let line = self.at(now);
        let free = now >= opens;
        let (over, full) = (own + need > line, used + need > top);
        let mut back = None;
        if over && !full {
            back = self.reaches(own + need);
            if let (None, Track::Line(l)) = (back, self) {
                if let Some(end) = l.end.filter(|_| l.per_sec > 0.0) {
                    back = Some(end + Track::ms_of(need / l.per_sec)); // a day ends: the next line starts at their use
                }
            }
        }
        BudgetGate {
            line,
            over,
            full,
            waits: (over || full) && !free,
            free,
            back: back.filter(|b| *b < opens),
            opens,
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

#[cfg(test)]
#[path = "tests/lines.rs"]
mod tests;
