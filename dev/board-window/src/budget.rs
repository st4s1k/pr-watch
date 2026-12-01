use crate::clock::Clock;
use crate::curve::{first_x, HOUR, WEEK_MS};
use crate::gate::{builds_of, own_line, pace_ms, piece_x, At, OwnLine, FREE_MS};
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;
use serde_json::{json, Value};

const ON: f64 = 1e-6;
const STEP: f64 = 0.5;
const IN_USE: f64 = 0.05;

pub struct Plan {
    pub line: Vec<Vec<At>>,
    pub dot: At,
    pub path: Vec<At>,
    pub out: Option<f64>,
    pub waits: bool,
    pub back: Option<At>,
    pub at: Option<f64>,
    pub share: Option<f64>,
    pub free: bool,
    pub others: f64,
}

impl Plan {
    pub fn json(&self) -> Value {
        json!({ "line": self.line, "dot": self.dot, "path": self.path, "out": self.out, "waits": self.waits, "back": self.back,
            "at": self.at, "share": self.share, "free": self.free, "others": self.others })
    }
}

fn median(ns: &[f64]) -> Option<f64> {
    let mut sorted = ns.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mid = sorted.len() / 2;
    match sorted.len() {
        0 => None,
        n if n % 2 == 1 => Some(sorted[mid]),
        _ => Some((sorted[mid - 1] + sorted[mid]) / 2.0),
    }
}

pub(crate) fn climb_rate(points: &[At]) -> Option<f64> {
    let gaps: Vec<f64> = points.windows(2).map(|w| w[1][0] - w[0][0]).collect();
    let step = median(&gaps).unwrap_or(0.0);
    let rates: Vec<f64> = points
        .windows(2)
        .filter(|w| w[1][0] - w[0][0] > step / 2.0)
        .map(|w| (w[1][1] - w[0][1]) / ((w[1][0] - w[0][0]) / HOUR))
        .filter(|r| *r > IN_USE)
        .collect();
    median(&rates)
}

fn line_reaches(own: &OwnLine, x: f64, y: f64, cap: f64) -> f64 {
    if own.curve.is_some() {
        return first_x(|t| own.at(t) >= y, x, cap).unwrap_or(f64::INFINITY);
    }
    if own.slope > 0.0 {
        x + (y - own.at(x)) / own.slope
    } else {
        f64::INFINITY
    }
}

fn meets_line(own: &OwnLine, x: f64, y: f64, rate: f64, cap: f64) -> f64 {
    if own.curve.is_some() {
        return first_x(|t| y + rate * (t - x) >= own.at(t), x, cap).unwrap_or(f64::INFINITY);
    }
    if rate > own.slope {
        x + (own.at(x) - y) / (rate - own.slope)
    } else {
        f64::INFINITY
    }
}

fn builds_path(from: At, own: &OwnLine, rate: f64, opens: f64) -> Vec<At> {
    let cap = opens.min(100.0);
    let mut way = vec![from];
    let [mut x, mut y] = from;
    if x < opens {
        if y > own.at(x) + ON {
            x = line_reaches(own, x, y, opens).min(cap);
        } else {
            let to = meets_line(own, x, y, rate, cap).min(cap);
            y += rate * (to - x);
            x = to;
        }
        way.push([x, y]);
        if x < cap && (y - own.at(x)).abs() < ON {
            let end = own.free().unwrap_or(f64::INFINITY).min(cap);
            if own.curve.is_some() {
                let mut t = x + STEP;
                while t < end {
                    way.push([t, own.at(t)]);
                    t += STEP;
                }
            }
            x = end;
            y = own.at(if own.free().is_some_and(|f| end >= f) {
                end - ON
            } else {
                end
            });
            way.push([x, y]);
        }
    }
    if x < 100.0 {
        way.push([100.0, y + rate * (100.0 - x)]);
    }
    way
}

fn line_pieces(own: &OwnLine, u: &Usage, tz: &TimeZone) -> Vec<Vec<At>> {
    if own.curve.is_some() {
        let free = own.free();
        if free.is_some_and(|f| f <= own.x0) {
            return vec![vec![[own.x0, 100.0], [100.0, 100.0]]];
        }
        let end = free.unwrap_or(f64::INFINITY).min(100.0);
        let mut path: Vec<At> = vec![];
        let mut x = own.x0;
        while x < end {
            path.push([x, own.at(x)]);
            x += STEP;
        }
        path.push([
            end,
            own.at(if free.is_some_and(|f| end >= f) {
                end - ON
            } else {
                end
            }),
        ]);
        if free.is_some_and(|f| f < 100.0) {
            path.extend([[end, 100.0], [100.0, 100.0]]);
        }
        return vec![path];
    }
    let to = own.end.unwrap_or(100.0);
    let pieces = &u.pieces;
    let xs: Vec<Option<f64>> = pieces.iter().map(|p| piece_x(u, &p.at, tz)).collect();
    let drawn: Vec<Vec<At>> = pieces
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let from = xs[i]?;
            let end = xs.get(i + 1).copied().flatten().unwrap_or(to);
            let (y0, slope) = (p.y0, p.per_day * 7.0 / 100.0);
            (end > from).then(|| vec![[from, y0], [end, y0 + slope * (end - from)]])
        })
        .collect();
    if drawn.is_empty() {
        vec![vec![[own.x0, own.y0], [to, own.at(to)]]]
    } else {
        drawn
    }
}

fn next_on(u: &Usage, room: &Value, tz: &TimeZone) -> Option<(f64, bool)> {
    if room["budget"] == true && room["fits"] == false {
        return match room["at"].as_f64() {
            Some(at) => Some((at, false)),
            None => Some((pace_ms(u, tz)?.to.to_f64()? - FREE_MS, true)),
        };
    }
    None
}

pub fn budget_plan(u: &Usage, room: &Value, tz: &TimeZone) -> Option<Plan> {
    let own0 = own_line(u, tz)?;
    let s = u.series()?;
    let [xn, total] = *s.points.last()?;
    let opens = if own0.curve.is_some() || u.gate.mode == Mode::AutoDaily {
        100.0
    } else {
        s.opens
    };
    let builds = &s.builds;
    let own = builds.last().map(|b| b[1]).or_else(|| builds_of(u))?;
    let others = if xn > 0.0 {
        (total - own).max(0.0) / xn
    } else {
        0.0
    };
    let rate = (if builds.len() > 1 {
        climb_rate(builds).unwrap_or(0.0)
    } else {
        0.0
    }) / HOUR;
    let way = builds_path([xn, own], &own0, rate, opens);
    let waits = xn < opens && own > own0.at(xn) + ON;
    let mut path: Vec<At> = vec![[xn, total]];
    let mut out: Option<f64> = None;
    if total < 100.0 {
        for &[x, y] in &way[1..] {
            let [x0, y0] = *path.last()?;
            let y1 = total + others * (x - xn) + (y - own);
            if y1 >= 100.0 {
                let at = if y1 == y0 {
                    x0
                } else {
                    x0 + (100.0 - y0) * (x - x0) / (y1 - y0)
                };
                out = Some(at);
                path.push([at, 100.0]);
                break;
            }
            path.push([x, y1]);
        }
    }
    let start = Clock::iso(&s.start, tz);
    let next = if waits && start.is_some() {
        next_on(u, room, tz)
    } else {
        None
    };
    let go = match (waits, next, start) {
        (false, ..) => None,
        (_, Some((at, _)), Some(start)) => {
            Some([xn.max((at - start.to_f64()?) / WEEK_MS * 100.0), own])
        }
        _ => way.get(1).copied(),
    };
    let back = go.filter(|g| next.is_some() || (g[0] < opens && (g[1] - own0.at(g[0])).abs() < ON));
    let free = back.is_some() && next.is_some_and(|n| n.1);
    Some(Plan {
        line: line_pieces(&own0, u, tz),
        dot: [xn, own],
        path,
        out: out.filter(|o| *o > xn),
        waits,
        at: back.and(next).map(|n| n.0),
        share: back.filter(|_| !free).map(|b| own0.at(b[0])),
        back,
        free,
        others: others * (100.0 / 7.0),
    })
}

pub fn allowed_of(u: &Usage, tz: &TimeZone) -> Option<f64> {
    let pace = pace_ms(u, tz);
    let now = match &pace {
        Some(l) => Some(l.x(l.now.to_f64()?)),
        None => u.line().and_then(|l| l.calendar),
    };
    if let (Some(line), Some(x)) = (own_line(u, tz), now) {
        return Some(line.at(x));
    }
    if u.gate.mode.day_line() {
        return Some(u.rate_from()? + u.allowed()?);
    }
    None
}

pub fn allowed_at(u: &Usage, minutes: f64, tz: &TimeZone) -> Option<f64> {
    let (pace, own) = (pace_ms(u, tz), own_line(u, tz));
    let (Some(l), Some(own)) = (pace, own) else {
        return allowed_of(u, tz);
    };
    let at = l.now.to_f64()? + minutes * 60000.0;
    (at < l.to.to_f64()? - FREE_MS).then(|| own.at(l.x(at)))
}

pub fn reaches_at(u: &Usage, used: f64, tz: &TimeZone) -> Option<f64> {
    let (l, own) = (pace_ms(u, tz)?, own_line(u, tz)?);
    if own.slope <= 0.0 {
        return None;
    }
    let mut x = own.x0 + (used - own.y0).max(0.0) / own.slope;
    if own.end.is_some_and(|end| x > end) {
        x = own.end? + (used - builds_of(u)?).max(0.0) / own.slope;
    }
    let at = l.to.to_f64()? - WEEK_MS + x / 100.0 * WEEK_MS;
    (at < l.to.to_f64()? - FREE_MS).then_some(at)
}
