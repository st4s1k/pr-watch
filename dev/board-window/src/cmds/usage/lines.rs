use super::workday::Workday;
use super::HOUR;
use crate::clock::Clock;
use crate::curve::{free_ms, softmax};
use crate::reader::gaterule::{Gate, Mode};
use crate::whole::Whole;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;

pub const DAY_SECS: f64 = 86400.0;

pub type Walk = Vec<(i64, f64)>;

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

    pub fn budget(budget: f64, start: i64, reset: i64) -> Line {
        Line {
            at0: start,
            y0: 0.0,
            per_sec: budget / Track::secs(reset - start),
            end: None,
        }
    }

    pub fn rate(rate: f64, rate_start: f64, start: i64) -> Line {
        Line {
            at0: start,
            y0: rate_start,
            per_sec: rate / DAY_SECS,
            end: None,
        }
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

    pub fn own_at(walk: &Walk, at: i64) -> f64 {
        walk.iter()
            .take_while(|(moment, _)| *moment <= at)
            .last()
            .map_or(0.0, |p| p.1)
    }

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
        let left = Track::secs(reset - day0);
        Line {
            at0: day0,
            y0: Line::own_at(walk, day0),
            per_sec: if left > 0.0 { room / left } else { 0.0 },
            end: Some(Line::next_day(day0, reset, tz)),
        }
    }
}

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

pub type LineFor<'a> = Box<dyn Fn(i64) -> Track + 'a>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    Line(Line),
    Curve(Curve),
}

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

    pub fn at(&self, at: i64) -> f64 {
        match self {
            Track::Line(l) => l.at(at),
            Track::Curve(c) => c.at(at),
        }
    }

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
                    back = Some(end + Track::ms_of(need / l.per_sec));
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
