use crate::gate::At;
use crate::reader::series::WeekSeries;
use prw_types::usagesums::UsageSums;
use serde_json::{json, Value};

const HOURS: u32 = 24;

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

struct Courses {
    all: Vec<At>,
    builds: Vec<At>,
    prwatch: Vec<At>,
}

impl Courses {
    fn at(&self, x: f64, after: bool) -> Who {
        let course = |path: &[At]| {
            if path.is_empty() {
                0.0
            } else {
                UsageSums::level(path, x, after)
            }
        };
        Who::of(
            course(&self.builds),
            course(&self.prwatch),
            UsageSums::level(&self.all, x, after),
        )
    }

    fn climbs(&self, a: f64, b: f64) -> Who {
        let up = |path: &[At]| UsageSums::climb(path, a, b);
        Who::of(up(&self.builds), up(&self.prwatch), up(&self.all))
    }

    fn gave_back(&self, a: f64, b: f64) -> f64 {
        UsageSums::gave_back(&self.all, a, b)
    }
}

pub fn allowed_day(used: f64, from: f64, to: f64) -> f64 {
    UsageSums::allowed_day(used, from, to)
}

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
    let band = |top: &dyn Fn(f64, f64, f64) -> f64| -> Vec<At> {
        xs.iter()
            .enumerate()
            .map(|(i, &x)| {
                let r = w.at(x, i > 0 && (x - xs[i - 1]).abs() < f64::EPSILON);
                let share = if r.all > 0.0 {
                    top(r.builds, r.prwatch, r.all) / r.all
                } else {
                    1.0
                };
                [x, floor + (r.all - start - floor) * share]
            })
            .collect()
    };
    let hour = (to - from) / f64::from(HOURS);
    let rows: Vec<Who> = (0..HOURS)
        .map(|h| w.climbs(from + f64::from(h) * hour, from + f64::from(h + 1) * hour))
        .collect();
    let sum = |key: fn(&Who) -> f64| rows.iter().map(key).sum::<f64>();
    let most = |key: fn(&Who) -> f64| rows.iter().map(key).fold(f64::NEG_INFINITY, f64::max);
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
