use crate::curve::{first_x, pause_y, shape_in, Shape, HOUR};
use crate::gate::At;
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use crate::spend::Lift;

const ON: f64 = 1e-7;
const STEP: f64 = 0.5;
const IN_USE: f64 = 0.05;

fn median(ns: &[f64]) -> Option<f64> {
    let mut sorted = ns.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    match sorted.len() {
        0 => None,
        n if n % 2 == 1 => Some(sorted[mid]),
        _ => Some(f64::midpoint(sorted[mid - 1], sorted[mid])),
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

pub struct Zig {
    pub path: Vec<At>,
    pub out: Option<f64>,
    pub meets: Option<f64>,
    pub waits: bool,
}

fn zigzag(usage: &Usage, lift: Option<&Lift>) -> Option<Zig> {
    let series = usage.series()?;
    let rate = climb_rate(&series.points)?;
    let first = *series.points.last()?;
    let slope = rate / HOUR;
    let base = Shape {
        points: usage.gate.points,
        ..shape_in(usage)
    };
    let opens = series.opens;
    let gap = if usage.gate.resume {
        usage.gate.gap.max(0.0)
    } else {
        0.0
    };
    let shape_at = |x: f64| Shape {
        points: base.points + lift.map_or(0.0, |l| l.at(x)),
        ..base
    };
    let pause_l = |x: f64| pause_y(&shape_at(x), 0.0, x, 0.0);
    let resume_l = |x: f64| {
        let sh = shape_at(x);
        let drop = if sh.follow.is_some() {
            gap
        } else {
            sh.points - (sh.points - gap).max(0.0)
        };
        pause_y(&sh, 0.0, x, drop)
    };
    let on = usage.gate.mode == Mode::Calendar;
    let holds = |x: f64| on && x < opens;
    let reaches = |line: &dyn Fn(f64) -> f64, y: f64, at: f64| {
        first_x(|x| line(x) >= y - ON, at, 100.0).unwrap_or(f64::INFINITY)
    };
    let [mut x, mut y] = first;
    let mut path: Vec<At> = vec![[x, y]];
    let mut held = holds(x)
        && if usage.held.is_some() {
            y > resume_l(x) + ON
        } else {
            y >= pause_l(x) - ON
        };
    let mut zig = Zig {
        path: vec![],
        out: None,
        meets: None,
        waits: held,
    };
    let mut step = 0;
    while step < 1000 && x < 100.0 && y < 100.0 {
        step += 1;
        if held && holds(x) {
            if gap > 0.0 {
                x = reaches(&resume_l, y, x).min(opens).min(100.0);
            } else {
                let flat = reaches(&pause_l, y, x).min(opens).min(100.0);
                if flat > x + 1e-9 {
                    x = flat;
                    path.push([x, y]);
                }
                if holds(x) {
                    let end = reaches(&pause_l, 100.0, x).min(opens).min(100.0);
                    let mut cur = x + STEP;
                    while cur < end {
                        path.push([cur, pause_l(cur)]);
                        cur += STEP;
                    }
                    x = end;
                    y = if pause_l(x) >= 100.0 - ON {
                        100.0
                    } else {
                        pause_l(x)
                    };
                }
            }
            if path.last().is_some_and(|p| p[0] < x) {
                path.push([x, y]);
            }
            held = false;
            if y >= 100.0 {
                break;
            }
            continue;
        }
        let hit = if holds(x) {
            first_x(
                |t| y + slope * (t - x) >= pause_l(t) - ON,
                x,
                opens.min(100.0),
            )
            .unwrap_or(f64::INFINITY)
        } else {
            f64::INFINITY
        };
        let full = x + (100.0 - y) / slope;
        let end = full
            .min(if hit >= x { hit } else { f64::INFINITY })
            .min(if holds(x) { opens } else { f64::INFINITY })
            .min(100.0);
        let at_hit = hit.is_finite() && (end - hit).abs() < f64::EPSILON;
        y = if (end - full).abs() < f64::EPSILON {
            100.0
        } else if at_hit {
            pause_l(end)
        } else {
            y + slope * (end - x)
        };
        x = end;
        path.push([x, y]);
        if at_hit {
            held = true;
            zig.meets.get_or_insert(x);
        }
    }
    if y >= 100.0 {
        zig.out = Some(x);
    }
    zig.path = path;
    Some(zig)
}

pub fn week_path_with(u: &Usage, lift: Option<&Lift>) -> Option<Zig> {
    zigzag(u, lift)
}
