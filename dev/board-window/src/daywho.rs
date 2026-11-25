// Who used the week, split for the Day view (the maintainer, 2026-10-21, to mockups/usage-modes panels 6, 7 and 11: "all
// looks good"): the builds', PR Watch's and your sessions' use as three bands, bottom to top, the area under the line split by each one's share of the
// week level (the part over the floor); and each hour of the day by who, counted by its climbs. Your sessions are the rest: all use less the builds' and PR Watch's, never
// under 0. As the terminal board's daybands.ts (gone with it).
use crate::gate::At;
use crate::paths::Paths;
use crate::reader::series::WeekSeries;
use serde_json::{json, Value};

const HOURS: usize = 24;

#[derive(Clone, Copy)]
struct Who {
    builds: f64,
    prwatch: f64,
    sessions: f64,
    all: f64,
}

impl Who {
    fn json(&self) -> Value {
        json!({ "builds": self.builds, "prwatch": self.prwatch, "sessions": self.sessions, "all": self.all })
    }

    fn of(builds: f64, prwatch: f64, all: f64) -> Who {
        Who {
            builds,
            prwatch,
            sessions: (all - builds - prwatch).max(0.0),
            all,
        }
    }
}

/// The week's courses: all use, the builds' and PR Watch's
struct Courses {
    all: Vec<At>,
    builds: Vec<At>,
    prwatch: Vec<At>,
}

impl Courses {
    /// Each who's level at `x`; `after` reads the level after a fall that sits at `x`
    fn at(&self, x: f64, after: bool) -> Who {
        let course = |path: &[At]| {
            if path.is_empty() {
                0.0
            } else {
                level(path, x, after)
            }
        };
        Who::of(
            course(&self.builds),
            course(&self.prwatch),
            level(&self.all, x, after),
        )
    }

    /// Each who's use from `a` to `b` by its climbs: a fall's drop is added back, so a reset never takes use away
    fn climbs(&self, a: f64, b: f64) -> Who {
        let up = |path: &[At]| moves(path, a, b).0;
        Who::of(up(&self.builds), up(&self.prwatch), up(&self.all))
    }

    /// What the falls inside `a` to `b` gave back
    fn gave_back(&self, a: f64, b: f64) -> f64 {
        moves(&self.all, a, b).1
    }
}

/// A path's height at `x`; `after`: past a fall that sits at `x` (two points at one x)
fn level(path: &[At], x: f64, after: bool) -> f64 {
    match path.iter().rev().find(|p| p[0] <= x) {
        Some(p) if after && p[0] == x => p[1],
        _ => Paths(path).height_at(x),
    }
}

/// A path's rises and its falls (as a positive number) from `a` to `b`, along its own points, so a fall's two points
/// are a pure fall; a fall right on `a` counts here, one right on `b` in the next
fn moves(path: &[At], a: f64, b: f64) -> (f64, f64) {
    if path.is_empty() {
        return (0.0, 0.0);
    }
    let mut walk = vec![[a, Paths(path).height_at(a)]];
    walk.extend(path.iter().filter(|p| p[0] >= a && p[0] < b));
    walk.push([b, Paths(path).height_at(b)]);
    walk.windows(2).fold((0.0, 0.0), |(up, down), w| {
        let d = w[1][1] - w[0][1];
        (up + d.max(0.0), down + (-d).max(0.0))
    })
}

/// What the week allows on a day from `from` to `to`, when `used` of it is used at `from`: what is left of it over the
/// days left (89.0 % left over 6 days: 14.8 % that day)
pub fn allowed_day(used: f64, from: f64, to: f64) -> f64 {
    (100.0 - used) / ((100.0 - from) / (to - from))
}

/// The day from `from` to `to`: the bands (heights from the level at `from`: all use is its line, and what shows of it,
/// the part over the chart's `floor`, is split by each one's share of the week level: builds, then PR Watch on top of
/// them, then all use), each hour's use by who (and all), the day's total and its most in an hour by who. Null without PR Watch's course
pub fn day_who(s: &WeekSeries, from: f64, to: f64, floor: f64) -> Value {
    if s.prwatch.is_empty() {
        return Value::Null;
    }
    let all = s.points.clone();
    let Some(last) = all.last().map(|p| p[0]) else {
        return Value::Null;
    };
    let w = Courses {
        all: all.clone(),
        builds: s.builds.clone(),
        prwatch: s.prwatch.clone(),
    };
    let mut xs = vec![from];
    xs.extend(all.iter().map(|p| p[0]).filter(|x| *x > from && *x < to));
    if last >= to {
        xs.push(to);
    }
    let start = w.at(from, false).all;
    // a band's top: the visible area (over the floor) under the line, by the band's share of the week level
    let band = |top: &dyn Fn(f64, f64, f64) -> f64| -> Vec<At> {
        xs.iter()
            .enumerate()
            .map(|(i, &x)| {
                let r = w.at(x, i > 0 && x == xs[i - 1]);
                let share = if r.all > 0.0 {
                    top(r.builds, r.prwatch, r.all) / r.all
                } else {
                    1.0
                };
                [x, floor + (r.all - start - floor) * share]
            })
            .collect()
    };
    let hour = (to - from) / HOURS as f64;
    let rows: Vec<Who> = (0..HOURS)
        .map(|h| w.climbs(from + h as f64 * hour, from + (h + 1) as f64 * hour))
        .collect();
    let sum = |key: fn(&Who) -> f64| rows.iter().map(key).sum::<f64>();
    let most = |key: fn(&Who) -> f64| rows.iter().map(key).fold(f64::NEG_INFINITY, f64::max);
    // the sessions' total is what is left of all use, so the four add up whatever an hour clamped
    let total = Who::of(sum(|r| r.builds), sum(|r| r.prwatch), sum(|r| r.all));
    let most = Who {
        builds: most(|r| r.builds),
        prwatch: most(|r| r.prwatch),
        sessions: most(|r| r.sessions),
        all: most(|r| r.all),
    };
    json!({
        "bands": { "builds": band(&|b, _, a| b.min(a)), "prwatch": band(&|b, p, a| (b + p).min(a)), "all": band(&|_, _, a| a) },
        "hours": rows.iter().map(Who::json).collect::<Vec<_>>(),
        "total": total.json(),
        "most": most.json(),
        "gave_back": Some(w.gave_back(from, to)).filter(|g| *g > 0.0),
    })
}

#[cfg(test)]
#[path = "tests/daywho.rs"]
mod tests;
