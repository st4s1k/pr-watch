// Who used the week, split for the Day view (the maintainer, 2026-10-21, to mockups/usage-modes panels 6, 7 and 11: "all
// looks good"): the builds', PR Watch's and your sessions' use as three bands, bottom to top, counted from 0 at the day's
// first hour; and each hour of the day by who. Your sessions are the rest: all use less the builds' and PR Watch's, never
// under 0. As the terminal board's daybands.ts (gone with it).
use crate::gate::At;
use crate::paths::height_at;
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
    /// Each who's use at `x`
    fn at(&self, x: f64) -> Who {
        let course = |path: &[At]| {
            if path.is_empty() {
                0.0
            } else {
                height_at(path, x)
            }
        };
        Who::of(
            course(&self.builds),
            course(&self.prwatch),
            height_at(&self.all, x),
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

/// A path's rises and its falls (as a positive number) from `a` to `b`, step by step over the points between them
fn moves(path: &[At], a: f64, b: f64) -> (f64, f64) {
    if path.is_empty() {
        return (0.0, 0.0);
    }
    let mut xs = vec![a];
    xs.extend(path.iter().map(|p| p[0]).filter(|x| *x > a && *x < b));
    xs.push(b);
    xs.windows(2).fold((0.0, 0.0), |(up, down), w| {
        let d = height_at(path, w[1]) - height_at(path, w[0]);
        (up + d.max(0.0), down + (-d).max(0.0))
    })
}

/// What the week allows on a day from `from` to `to`, when `used` of it is used at `from`: what is left of it over the
/// days left (89.0 % left over 6 days: 14.8 % that day)
pub fn allowed_day(used: f64, from: f64, to: f64) -> f64 {
    (100.0 - used) / ((100.0 - from) / (to - from))
}

/// The day from `from` to `to`: the bands (cumulative from 0 at `from`: builds, then PR Watch on top of them, then all
/// use), each hour's use by who (and all), the day's total and its most in an hour by who. Null without PR Watch's course
pub fn day_who(s: &WeekSeries, from: f64, to: f64) -> Value {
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
    let start = w.at(from);
    let band = |top: &dyn Fn(f64, f64, f64) -> f64| -> Vec<At> {
        xs.iter()
            .map(|&x| {
                let r = w.at(x);
                [
                    x,
                    top(
                        r.builds - start.builds,
                        r.prwatch - start.prwatch,
                        r.all - start.all,
                    ),
                ]
            })
            .collect()
    };
    let hour = (to - from) / HOURS as f64;
    let rows: Vec<Who> = (0..HOURS)
        .map(|h| {
            w.climbs(from + h as f64 * hour, from + (h + 1) as f64 * hour)
        })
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
mod tests {
    use super::*;

    // Thu 12 Nov's shape: the week climbs, falls (a reset), climbs on; the builds fall with it
    fn series() -> WeekSeries {
        WeekSeries {
            points: vec![[0.0, 30.0], [6.0, 40.0], [8.0, 5.0], [16.0, 10.0], [24.0, 20.0]],
            builds: vec![[0.0, 10.0], [6.0, 14.0], [8.0, 4.0], [24.0, 8.0]],
            prwatch: vec![[0.0, 1.0], [24.0, 2.0]],
            ..Default::default()
        }
    }

    fn num(v: &Value, k: &str) -> f64 {
        v[k].as_f64().unwrap()
    }

    #[test]
    fn a_day_with_falls_counts_its_climbs() {
        let d = day_who(&series(), 0.0, 24.0);
        let t = &d["total"];
        assert!(num(t, "all") > 0.0);
        assert!((num(t, "all") - (num(t, "builds") + num(t, "prwatch") + num(t, "sessions"))).abs() < 1e-9);
        assert!(d["hours"].as_array().unwrap().iter().all(|h| num(h, "all") >= 0.0 && num(h, "sessions") >= 0.0));
        // the climbs: 10 + 5 + 10 in all, 8 of them the builds', 1 PR Watch's
        assert!((num(t, "all") - 25.0).abs() < 1e-9, "{t}");
        assert!((num(t, "builds") - 8.0).abs() < 1e-9 && (num(t, "sessions") - 16.0).abs() < 1e-9, "{t}");
    }

    #[test]
    fn the_reset_row_is_the_sum_of_the_drops() {
        let d = day_who(&series(), 0.0, 24.0);
        assert!((num(&d, "gave_back") - 35.0).abs() < 1e-9, "{d}");
    }

    #[test]
    fn a_day_with_no_fall_reads_its_levels_and_has_no_reset_row() {
        let s = WeekSeries {
            points: vec![[0.0, 30.0], [24.0, 45.0]],
            builds: vec![[0.0, 1.0], [24.0, 4.0]],
            prwatch: vec![[0.0, 0.0], [24.0, 2.0]],
            ..Default::default()
        };
        let d = day_who(&s, 0.0, 24.0);
        assert!((num(&d["total"], "all") - 15.0).abs() < 1e-9);
        assert!((num(&d["total"], "builds") - 3.0).abs() < 1e-9);
        assert!(d["gave_back"].is_null());
    }
}
