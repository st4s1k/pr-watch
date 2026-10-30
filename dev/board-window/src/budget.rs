// The builds' line on the week chart and the week from now: the twin of devboard/hooks/budget.ts budgetPlan, allowedAt and
// reachesAt (and zigzag.ts climbRate, dayroom.ts nextOn). The builds wait while their own use is over their line; the week from now is
// you and PR Watch at this week's pace, the builds along their line (flat while they wait, then on it; under it, at their
// usual pace up to it; in the week's last 12 h at their usual pace); where it reaches 100 % the week runs out. Same
// float order as the TypeScript, so the numbers agree.
use crate::clock::iso;
use crate::curve::{first_x, HOUR, WEEK_MS};
use crate::gate::{builds_of, mode_now, own_line, pace_ms, piece_x, At, OwnLine, FREE_MS};
use crate::read::{list, points};
use jiff::tz::TimeZone;
use serde_json::Value;

const ON: f64 = 1e-6; // this near their line, in % of the week, is on it
const STEP: f64 = 0.5; // x, in % of the week's time, between the points of a curve drawn
const IN_USE: f64 = 0.05; // a step that used less, in % of the week an hour, is an idle one

/// The budget's numbers for the week chart and the card
pub struct Plan {
    pub line: Vec<Vec<At>>, // the builds' line, a path for each piece of it
    pub dot: At,            // their use now
    pub path: Vec<At>,      // the week from now, the last point where it ends
    pub out: Option<f64>, // where the week runs out; none when not before the reset, or out already
    pub waits: bool,      // the builds wait now: over their line
    pub back: Option<At>, // where they go on: where the next build's room comes, else where their line reaches them
    pub at: Option<f64>,  // that go-on in ms when the next build's room gave it, not rounded
    pub share: Option<f64>, // their line there; none when only the week's last 12 h let them
    pub free: bool,       // they go on only as the week's last 12 h start
    pub others: f64,      // you and PR Watch together, % of the week a day, at this week's pace
}

/// The middle one, or the mean of the middle two; none with none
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

/// This week's usual pace: the median of its steps with use (one under half a step left out), in % of the week an hour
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

/// Where their line gets up to `y` going on from `x`, to `cap`; infinity when it does not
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

/// Where what they use, from (`x`, `y`) at `rate`, meets their line, to `cap`; infinity when it does not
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

/// The builds' way from `from` (their dot) to the reset: flat while over their line, then on it; under it, at `rate`
/// (% of the week used per % of its time) up to it; past `opens` (the week's last 12 h), at `rate`
fn builds_path(from: At, own: &OwnLine, rate: f64, opens: f64) -> Vec<At> {
    let cap = opens.min(100.0);
    let mut way = vec![from];
    let [mut x, mut y] = from;
    if x < opens {
        if y > own.at(x) + ON {
            x = line_reaches(own, x, y, opens).min(cap); // flat till it is reached
        } else {
            let to = meets_line(own, x, y, rate, cap).min(cap); // up to the line
            y += rate * (to - x);
            x = to;
        }
        way.push([x, y]);
        if x < cap && (y - own.at(x)).abs() < ON {
            // on it: along it to its end
            let end = own.free().unwrap_or(f64::INFINITY).min(cap); // a curve's: where they are free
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

/// The builds' line as drawn, a path for each piece: a curve sampled to where the builds are free (then 100 %);
/// auto (daily)'s each piece the gate kept (each from its start to the next one's, the last to the day's end); else the one line
fn line_pieces(own: &OwnLine, u: &Value, tz: &TimeZone) -> Vec<Vec<At>> {
    if own.curve.is_some() {
        let free = own.free();
        if free.is_some_and(|f| f <= own.x0) {
            return vec![vec![[own.x0, 100.0], [100.0, 100.0]]]; // free before the line starts (a refill)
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
    let pieces = list(&u["gate_pieces"]);
    let xs: Vec<Option<f64>> = pieces
        .iter()
        .map(|p| piece_x(u, p["at"].as_str()?, tz))
        .collect();
    let drawn: Vec<Vec<At>> = pieces
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let from = xs[i]?;
            let end = xs.get(i + 1).copied().flatten().unwrap_or(to);
            let (y0, slope) = (
                p["y0"].as_f64().unwrap_or(0.0),
                p["per_day"].as_f64().unwrap_or(0.0) * 7.0 / 100.0,
            );
            (end > from).then(|| vec![[from, y0], [end, y0 + slope * (end - from)]])
        })
        .collect();
    if drawn.is_empty() {
        vec![vec![[own.x0, own.y0], [to, own.at(to)]]]
    } else {
        drawn
    }
}

/// When the next build goes on, as the gate's room says it (dayroom.ts nextOn): its room's time, else where the week's
/// last 12 h start (`free`); none when it fits or no next build is known. In the read's gate_next otherwise
fn next_on(u: &Value, room: &Value, tz: &TimeZone) -> Option<(f64, bool)> {
    if room["budget"] == true && room["fits"] == false {
        return match room["at"].as_f64() {
            Some(at) => Some((at, false)),
            None => Some((pace_ms(u, tz)?.to as f64 - FREE_MS, true)),
        };
    }
    Some((
        u["gate_next"]["at"].as_f64()?,
        u["gate_next"]["free"] == true,
    ))
}

/// The budget's numbers for the week chart and the card; none outside the modes with a line of their own or with no week read
pub fn budget_plan(u: &Value, room: &Value, tz: &TimeZone) -> Option<Plan> {
    let own0 = own_line(u, tz)?;
    let s = &u["series"];
    let [xn, total] = *points(&s["points"]).last()?;
    let opens = if own0.curve.is_some() || mode_now(u) == "auto-daily" {
        100.0
    } else {
        s["opens"].as_f64().unwrap_or(100.0)
    }; // the autos hold to the reset
    let builds = points(&s["builds"]);
    let own = builds.last().map_or_else(|| builds_of(u), |b| b[1]);
    let from = s["from"].as_f64().unwrap_or(0.0);
    let others = if xn > from {
        (total - own).max(0.0) / (xn - from)
    } else {
        0.0
    }; // % used per % of time
    let rate = (if builds.len() > 1 {
        climb_rate(&builds).unwrap_or(0.0)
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
    let start = iso(s["start"].as_str().unwrap_or(""), tz);
    let next = if waits && start.is_some() {
        next_on(u, room, tz)
    } else {
        None
    }; // the next build's room: the one go-on
    let go = match (waits, next, start) {
        (false, ..) => None,
        (_, Some((at, _)), Some(start)) => {
            Some([xn.max((at - start as f64) / WEEK_MS * 100.0), own])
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

/// Where the builds' line is now, % of the week; none outside the modes with a line of their own or with no calendar
/// read; a day line's from the read's words when no pace line was read
pub fn allowed_of(u: &Value, tz: &TimeZone) -> Option<f64> {
    let pace = pace_ms(u, tz);
    let now = match &pace {
        Some(l) => Some(l.x(l.now as f64)),
        None => u["calendar"].as_f64(),
    };
    if let (Some(line), Some(x)) = (own_line(u, tz), now) {
        return Some(line.at(x));
    }
    let day_line = matches!(mode_now(u).as_str(), "rate" | "auto-daily");
    if day_line {
        return Some(u["gate_rate_from"].as_f64()? + u["gate_allowed"].as_f64()?);
    }
    None
}

/// The builds' line `minutes` after the read, % of the week; none from the week's last 12 h on (nothing waits then)
pub fn allowed_at(u: &Value, minutes: f64, tz: &TimeZone) -> Option<f64> {
    let (pace, own) = (pace_ms(u, tz), own_line(u, tz));
    let (Some(l), Some(own)) = (pace, own) else {
        return allowed_of(u, tz);
    };
    let at = l.now as f64 + minutes * 60000.0;
    (at < l.to as f64 - FREE_MS).then(|| own.at(l.x(at)))
}

/// When the builds' line reaches `used` %, in ms, not rounded; none when it does not before the week's last 12 h, or with
/// no pace line read (a rate's, past its day's end: the next day's line starts at their use)
pub fn reaches_at(u: &Value, used: f64, tz: &TimeZone) -> Option<f64> {
    let (l, own) = (pace_ms(u, tz)?, own_line(u, tz)?);
    if own.slope <= 0.0 {
        return None;
    }
    let mut x = own.x0 + (used - own.y0).max(0.0) / own.slope;
    if own.end.is_some_and(|end| x > end) {
        x = own.end? + (used - builds_of(u)).max(0.0) / own.slope; // the next day's line climbs what is still needed
    }
    let at = l.to as f64 - WEEK_MS + x / 100.0 * WEEK_MS;
    (at < l.to as f64 - FREE_MS).then_some(at)
}
