// What the gate does this week, as the chart's numbers need it: the twin of devboard/hooks/gate.ts (modeNow, keepLine,
// ownLine and what they use, the resume line and the calendar). The gate is "on" wherever the builds have a line of their
// own, so there is no gateOf here.
use crate::clock::{self, iso};
use crate::curve::{builds_y, free_x, shape_of, Shape, DAY_END, RATE, WEEK_MS};
use crate::read::list;
use jiff::tz::TimeZone;
use serde_json::Value;

pub const FREE_MS: f64 = 12.0 * 3600.0 * 1000.0; // no pause in the week's last 12 h
pub const GAP: f64 = 5.0; // the resume line's gap when gate.json says none

/// A point of a path: x in % of the week's time, y in % of the week used
pub type At = [f64; 2];

/// What builds may use: gate.json's mode as the read says it; before it says one (an older read), what the fields say
pub fn mode_now(u: &Value) -> String {
    if let Some(m) = u["gate_mode"].as_str() {
        return m.to_string();
    }
    let said = |key: &str| !u[key].is_null();
    let mode = if said("gate_budget") {
        "budget"
    } else if u["gate_on"] == false {
        if said("gate_keep") {
            "share"
        } else {
            "whole"
        }
    } else {
        "calendar"
    };
    mode.to_string()
}

/// Where builds stop for the share kept, % of the week used; none with no keep
pub fn keep_line(u: &Value) -> Option<f64> {
    Some(100.0 - u["gate_keep"].as_f64()?)
}

/// The builds' own use so far, % of the week: the hours' last builds point, else the read's words; 0 when neither said it
pub fn builds_of(u: &Value) -> f64 {
    let last = list(&u["series"]["builds"])
        .last()
        .and_then(|p| p[1].as_f64());
    last.or(u["gate_builds"].as_f64()).unwrap_or(0.0)
}

/// Your usual end of day, hours: the learned one, else 18:00
pub fn day_end_of(u: &Value) -> f64 {
    u["gate_day_end"].as_f64().unwrap_or(DAY_END)
}

/// The pace line's start, end and read time, in ms
pub struct Pace {
    pub from: i64,
    pub to: i64,
    pub now: i64,
}

/// The pace line; none when not read
pub fn pace_ms(u: &Value, tz: &TimeZone) -> Option<Pace> {
    let at = |key: &str| iso(u["pace_line"][key].as_str()?, tz);
    let (from, to, now) = (at("from")?, at("to")?, at("now")?);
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
pub fn piece_x(u: &Value, at: &str, tz: &TimeZone) -> Option<f64> {
    week_x(&pace_ms(u, tz), iso(at, tz)?)
}

/// The builds' own curve (auto's): its numbers, where it starts and where the builds are free (none: never)
pub struct Curve {
    shape: Shape,
    from: f64,
    free: Option<f64>,
}

/// The builds' own line, from a start point at a slope (the budget's and the rate's are one line); `end` where it stops
/// (a rate's day end), none at the reset; or a curve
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
    clock::day_start(start + 36 * 3600 * 1000, reset, tz)
}

/// The builds' line: the budget's, from [where the pace line starts, 0] up to the budget at the reset; auto's curve; the
/// rate's, from [where the day starts, their use then] up by the rate over a day (auto (daily): the last piece the gate
/// kept, else the rate the read says); none in the other choices, and a day's line with no pace line read
pub fn own_line(u: &Value, tz: &TimeZone) -> Option<OwnLine> {
    let pace = pace_ms(u, tz);
    let mode = mode_now(u);
    let from = u["series"]["from"]
        .as_f64()
        .or_else(|| week_x(&pace, pace.as_ref()?.from))
        .unwrap_or(0.0);
    let line = |x0, y0, slope, end| OwnLine {
        x0,
        y0,
        slope,
        end,
        curve: None,
    };
    if mode == "budget" {
        if let Some(budget) = u["gate_budget"].as_f64() {
            return Some(line(from, 0.0, budget / (100.0 - from), None));
        }
    }
    if mode == "auto" {
        let shape = shape_of(u);
        let free = pace.as_ref().and_then(|p| free_x(&shape, p.to, tz));
        let curve = Curve { shape, from, free };
        return Some(OwnLine {
            curve: Some(curve),
            ..line(from, 0.0, 0.0, None)
        });
    }
    let reset = pace.as_ref()?.to;
    if mode == "auto-daily" {
        let piece = list(&u["gate_pieces"]).last();
        let at = piece.and_then(|p| iso(p["at"].as_str()?, tz));
        if let (Some(p), Some(at)) = (piece, at) {
            if let Some(x0) = week_x(&pace, at) {
                let end = week_x(
                    &pace,
                    next_day(clock::day_start(at, reset, tz)?, reset, tz)?,
                )?;
                let slope = p["per_day"].as_f64().unwrap_or(0.0) * 7.0 / 100.0;
                return Some(line(x0, p["y0"].as_f64().unwrap_or(0.0), slope, Some(end)));
            }
        }
    }
    let per_day = if mode == "auto-daily" {
        u["gate_auto_rate"].as_f64()
    } else {
        Some(u["gate_rate"].as_f64().unwrap_or(RATE))
    };
    if mode != "rate" && mode != "auto-daily" {
        return None;
    }
    let start = clock::day_start(pace.as_ref()?.now, reset, tz)?;
    let (y0, per_day) = (u["gate_rate_from"].as_f64()?, per_day?);
    // (their use at that start is the read's, up to a minute old: a minute's slip once a day)
    Some(line(
        week_x(&pace, start)?,
        y0,
        per_day * 7.0 / 100.0,
        week_x(&pace, next_day(start, reset, tz)?),
    ))
}

/// The week used as the gate reads it: with its tenths when the read said them, else the whole %
pub fn used_of(u: &Value) -> f64 {
    u["week_used"]
        .as_f64()
        .or(u["week"].as_f64())
        .unwrap_or(0.0)
}

/// Whether the builds have a line of their own: the budget's, the rate's, auto's or auto (daily)'s
pub fn own_mode(u: &Value) -> bool {
    ["budget", "rate", "auto", "auto-daily"].contains(&mode_now(u).as_str())
}

/// The pause points as set (0 when not said)
pub fn points_of(u: &Value) -> f64 {
    u["gate_points"].as_f64().unwrap_or(0.0)
}

/// The resume line's switch: on unless gate.json says false
pub fn resume_on(u: &Value) -> bool {
    u["gate_resume"] != false
}

/// Where builds go on after a wait, in points: the resume line (the pause line less the gap), or the pause line with
/// its switch off
pub fn resume_of(u: &Value) -> f64 {
    if !resume_on(u) {
        return points_of(u);
    }
    (points_of(u) - u["gate_gap"].as_f64().unwrap_or(GAP).max(0.0)).max(0.0)
}

/// The calendar now, in % of the week: exact from the pace line when it was read, else the read's whole %
pub fn calendar_of(u: &Value, tz: &TimeZone) -> Option<f64> {
    match pace_ms(u, tz) {
        Some(l) => Some((l.now - l.from) as f64 / (l.to - l.from) as f64 * 100.0),
        None => u["calendar"].as_f64(),
    }
}
