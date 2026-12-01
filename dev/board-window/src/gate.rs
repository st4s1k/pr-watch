use crate::clock::Clock;
use crate::cmds::usage::lines::Line;
use crate::curve::{builds_y, free_x, shape_of, Shape, DAY_END, WEEK_MS};
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;

pub const FREE_MS: f64 = 12.0 * 3600.0 * 1000.0;
pub type At = [f64; 2];

pub fn keep_line(u: &Usage) -> Option<f64> {
    Some(100.0 - u.keep?)
}

pub fn builds_of(u: &Usage) -> Option<f64> {
    u.series()
        .and_then(|s| s.builds.last())
        .map(|p| p[1])
        .or_else(|| u.builds())
}

pub fn day_end_of(u: &Usage) -> f64 {
    u.day_end.unwrap_or(DAY_END)
}

pub struct Pace {
    pub from: i64,
    pub to: i64,
    pub now: i64,
}

pub fn pace_ms(u: &Usage, tz: &TimeZone) -> Option<Pace> {
    let line = u.pace_line.as_ref()?;
    let (from, to, now) = (
        Clock::iso(&line.from, tz)?,
        Clock::iso(&line.to, tz)?,
        Clock::iso(&line.now, tz)?,
    );
    (to > from).then_some(Pace { from, to, now })
}

impl Pace {
    pub fn x(&self, ms: f64) -> f64 {
        (ms - (self.to.to_f64().unwrap_or_default() - WEEK_MS)) / WEEK_MS * 100.0
    }
}

fn week_x(pace: &Option<Pace>, ms: i64) -> Option<f64> {
    Some(pace.as_ref()?.x(ms.to_f64()?))
}

pub fn piece_x(u: &Usage, at: &str, tz: &TimeZone) -> Option<f64> {
    week_x(&pace_ms(u, tz), Clock::iso(at, tz)?)
}

pub struct Curve {
    shape: Shape,
    from: f64,
    free: Option<f64>,
}

pub struct OwnLine {
    pub x0: f64,
    pub y0: f64,
    pub slope: f64,
    pub end: Option<f64>,
    pub curve: Option<Curve>,
}

impl OwnLine {
    pub fn at(&self, x: f64) -> f64 {
        match &self.curve {
            Some(c) => builds_y(&c.shape, c.from, x, c.free),
            None => self.y0 + self.slope * (x - self.x0),
        }
    }

    pub fn free(&self) -> Option<f64> {
        self.curve.as_ref()?.free
    }
}

fn next_day(start: i64, reset: i64, tz: &TimeZone) -> Option<i64> {
    Clock::day_start(start + 36 * 3600 * 1000, reset, tz)
}

pub fn own_line(u: &Usage, tz: &TimeZone) -> Option<OwnLine> {
    let pace = pace_ms(u, tz);
    let mode = u.gate.mode;
    let line = |x0, y0, slope, end| OwnLine {
        x0,
        y0,
        slope,
        end,
        curve: None,
    };
    if let Some(budget) = u.budget() {
        return Some(line(0.0, 0.0, budget / 100.0, None));
    }
    if u.gate.from_now() {
        let piece = u.pieces.last()?;
        let x0 = week_x(&pace, Clock::iso(&piece.at, tz)?)?;
        return Some(line(x0, piece.y0, piece.per_day * 7.0 / 100.0, None));
    }
    if mode == Mode::Rate {
        return Some(line(
            0.0,
            u.gate.rate_start,
            u.gate.rate * 7.0 / 100.0,
            None,
        ));
    }
    if mode == Mode::Auto {
        let shape = shape_of(&u.gate);
        let free = pace.as_ref().and_then(|p| free_x(&shape, p.to, tz));
        let curve = Curve {
            shape,
            from: 0.0,
            free,
        };
        return Some(OwnLine {
            curve: Some(curve),
            ..line(0.0, 0.0, 0.0, None)
        });
    }
    let reset = pace.as_ref()?.to;
    if mode == Mode::AutoDaily {
        if let Some(piece) = u.pieces.last() {
            if let Some(x0) =
                Clock::iso(&piece.at, tz).and_then(|at| week_x(&pace, at).map(|x| (x, at)))
            {
                let (x0, at) = x0;
                let end = week_x(
                    &pace,
                    next_day(Clock::day_start(at, reset, tz)?, reset, tz)?,
                )?;
                let slope = piece.per_day * 7.0 / 100.0;
                return Some(line(x0, piece.y0, slope, Some(end)));
            }
        }
    }
    let per_day = u.day_rate();
    if !mode.day_line() {
        return None;
    }
    let start = Clock::day_start(pace.as_ref()?.now, reset, tz)?;
    let (y0, per_day) = (u.rate_from()?, per_day?);
    Some(line(
        week_x(&pace, start)?,
        y0,
        per_day * 7.0 / 100.0,
        week_x(&pace, next_day(start, reset, tz)?),
    ))
}

pub fn used_of(u: &Usage) -> Option<f64> {
    u.used()
}

fn week_line(u: &Usage, tz: &TimeZone) -> Option<Line> {
    let pace = pace_ms(u, tz)?;
    Some(Line::week(used_of(u)?, pace.now, pace.to))
}

pub fn week_rate(u: &Usage, tz: &TimeZone) -> Option<f64> {
    week_line(u, tz)
        .map(|l| l.per_day())
        .filter(|per_day| *per_day > 0.0)
}

pub fn week_line_path(u: &Usage, tz: &TimeZone) -> Option<Vec<At>> {
    let (pace, l) = (
        pace_ms(u, tz)?,
        week_line(u, tz).filter(|_| u.gate.mode == Mode::Line)?,
    );
    let end = l.end?;
    Some(vec![
        [pace.x(l.at0.to_f64()?), l.y0],
        [pace.x(end.to_f64()?), l.at(end)],
    ])
}

pub fn own_mode(u: &Usage) -> bool {
    u.gate.mode.own_line()
}

pub fn points_of(u: &Usage) -> f64 {
    u.gate.points
}

pub fn resume_on(u: &Usage) -> bool {
    u.gate.resume
}

pub fn resume_of(u: &Usage) -> f64 {
    if !resume_on(u) {
        return points_of(u);
    }
    (points_of(u) - u.gate.gap.max(0.0)).max(0.0)
}

pub fn calendar_of(u: &Usage, tz: &TimeZone) -> Option<f64> {
    match pace_ms(u, tz) {
        Some(l) => Some((l.now - l.from).to_f64()? / (l.to - l.from).to_f64()? * 100.0),
        None => u.line()?.calendar,
    }
}
