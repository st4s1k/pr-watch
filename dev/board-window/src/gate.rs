// What the gate does this week, as the chart's numbers need it: it was devboard/hooks/gate.ts (keepLine, ownLine and what
// they use, the resume line and the calendar), on the typed Usage (reader/usage.rs). The gate is "on" wherever the builds have
// a line of their own, so there is no gateOf here.
use crate::clock::Clock;
use crate::cmds::usage::lines::Line;
use crate::curve::{builds_y, free_x, shape_of, Shape, DAY_END, WEEK_MS};
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use jiff::tz::TimeZone;

pub const FREE_MS: f64 = 12.0 * 3600.0 * 1000.0; // no pause in the week's last 12 h
/// A point of a path: x in % of the week's time, y in % of the week used
pub type At = [f64; 2];

/// Where builds stop for the share kept, % of the week used; none with no keep
pub fn keep_line(u: &Usage) -> Option<f64> {
    Some(100.0 - u.keep?)
}

/// The builds' own use so far, % of the week: the hours' last builds point, else the line's words; none when neither said it
pub fn builds_of(u: &Usage) -> Option<f64> {
    u.series()
        .and_then(|s| s.builds.last())
        .map(|p| p[1])
        .or_else(|| u.builds())
}

/// Your usual end of day, hours: the learned one, else 18:00
pub fn day_end_of(u: &Usage) -> f64 {
    u.day_end.unwrap_or(DAY_END)
}

/// The pace line's start, end and read time, in ms
pub struct Pace {
    pub from: i64,
    pub to: i64,
    pub now: i64,
}

/// The pace line; none when not read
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
    /// A moment's x, in % of the week's time (the week starts a week before the pace line ends)
    pub fn x(&self, ms: f64) -> f64 {
        (ms - (self.to as f64 - WEEK_MS)) / WEEK_MS * 100.0
    }
}

/// A moment's x, in % of the week's time; none with no pace line
fn week_x(pace: &Option<Pace>, ms: i64) -> Option<f64> {
    Some(pace.as_ref()?.x(ms as f64))
}

/// A piece's start (an ISO time of the pieces file), x in % of the week's time
pub fn piece_x(u: &Usage, at: &str, tz: &TimeZone) -> Option<f64> {
    week_x(&pace_ms(u, tz), Clock::iso(at, tz)?)
}

/// The builds' own curve (auto's): its numbers, where it starts and where the builds are free (none: never)
pub struct Curve {
    shape: Shape,
    from: f64,
    free: Option<f64>,
}

/// The builds' own line, from a start point at a slope (the budget's and the rate's are one line); `end` where it stops
/// (a day's end), none at the reset; or a curve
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

    /// Where a curve goes to 100 %; none for a line or a curve that never does
    pub fn free(&self) -> Option<f64> {
        self.curve.as_ref()?.free
    }
}

/// The 36 h after a day's start fall in the next day, 23 to 25 h on: the next day's start
fn next_day(start: i64, reset: i64, tz: &TimeZone) -> Option<i64> {
    Clock::day_start(start + 36 * 3600 * 1000, reset, tz)
}

/// The builds' line: the budget's, from [the week's start, 0] up to the budget at the reset; auto's curve; the
/// rate's, from [the week's start, its start %] up by the rate over a day, or from now: the last piece the gate kept; auto (daily)'s: the last piece the gate
/// kept, else the rate the read says; none in the other choices, and a day's line with no pace line read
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
        // the last piece the gate kept: from the builds' use when the rate was set, rising by the rate to the reset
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
    // (their use at that start is the read's, up to a minute old: a minute's slip once a day)
    Some(line(
        week_x(&pace, start)?,
        y0,
        per_day * 7.0 / 100.0,
        week_x(&pace, next_day(start, reset, tz)?),
    ))
}

/// The week used as the gate reads it: with its tenths when the line said them, else the whole %; none with no line read
pub fn used_of(u: &Usage) -> Option<f64> {
    u.used()
}

/// The week's line (cmds/usage/lines.rs's, the gate's too): from the week used at the read to 100 % at the reset; none with no usage
/// or pace line read
fn week_line(u: &Usage, tz: &TimeZone) -> Option<Line> {
    let pace = pace_ms(u, tz)?;
    Some(Line::week(used_of(u)?, pace.now, pace.to))
}

/// The week's line's slope in % a day; none with no usage or pace line read, or past the reset
pub fn week_rate(u: &Usage, tz: &TimeZone) -> Option<f64> {
    week_line(u, tz)
        .map(|l| l.per_day())
        .filter(|per_day| *per_day > 0.0)
}

/// The week's line as the chart draws it, from its start to its end; none outside the line mode
pub fn week_line_path(u: &Usage, tz: &TimeZone) -> Option<Vec<At>> {
    let (pace, l) = (
        pace_ms(u, tz)?,
        week_line(u, tz).filter(|_| u.gate.mode == Mode::Line)?,
    );
    let end = l.end?;
    Some(vec![
        [pace.x(l.at0 as f64), l.y0],
        [pace.x(end as f64), l.at(end)],
    ])
}

/// Whether the builds have a line of their own: the budget's, the rate's, auto's or auto (daily)'s
pub fn own_mode(u: &Usage) -> bool {
    u.gate.mode.own_line()
}

/// The pause points as set (0 when not said)
pub fn points_of(u: &Usage) -> f64 {
    u.gate.points
}

/// The resume line's switch: on unless gate.json says false
pub fn resume_on(u: &Usage) -> bool {
    u.gate.resume
}

/// Where builds go on after a wait, in points: the resume line (the pause line less the gap), or the pause line with
/// its switch off
pub fn resume_of(u: &Usage) -> f64 {
    if !resume_on(u) {
        return points_of(u);
    }
    (points_of(u) - u.gate.gap.max(0.0)).max(0.0)
}

/// The calendar now, in % of the week: exact from the pace line when it was read, else the line's whole %; none with neither
pub fn calendar_of(u: &Usage, tz: &TimeZone) -> Option<f64> {
    match pace_ms(u, tz) {
        Some(l) => Some((l.now - l.from) as f64 / (l.to - l.from) as f64 * 100.0),
        None => u.line()?.calendar,
    }
}
