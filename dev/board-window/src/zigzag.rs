use crate::curve::{first_x, pause_y, shape_of, HOUR};
use crate::gate::{points_of, resume_of, At};
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;

const ON: f64 = 1e-7;
const STEP: f64 = 0.5;
const IN_USE: f64 = 0.05;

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

pub struct Zig {
    pub path: Vec<At>,
    pub out: Option<f64>,
    pub meets: Option<f64>,
    pub waits: bool,
}

fn zigzag(u: &Usage) -> Option<Zig> {
    let s = u.series()?;
    let rate = climb_rate(&s.points)?;
    let first = *s.points.last()?;
    let k = rate / HOUR;
    let sh = shape_of(&u.gate);
    let opens = s.opens;
    let (pause, resume) = (points_of(u), resume_of(u));
    let pause_l = |x: f64| pause_y(&sh, 0.0, x, 0.0);
    let resume_l = |x: f64| pause_y(&sh, 0.0, x, pause - resume);
    let on = u.gate.mode == Mode::Calendar;
    let holds = |x: f64| on && x < opens;
    let reaches = |line: &dyn Fn(f64) -> f64, y: f64, at: f64| {
        first_x(|x| line(x) >= y - ON, at, 100.0).unwrap_or(f64::INFINITY)
    };
    let [mut x, mut y] = first;
    let mut path: Vec<At> = vec![[x, y]];
    let mut held = holds(x)
        && if u.held.is_some() {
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
    let mut n = 0;
    while n < 1000 && x < 100.0 && y < 100.0 {
        n += 1;
        if held && holds(x) {
            if resume < pause {
                x = reaches(&resume_l, y, x).min(opens).min(100.0);
            } else {
                let flat = reaches(&pause_l, y, x).min(opens).min(100.0);
                if flat > x + 1e-9 {
                    x = flat;
                    path.push([x, y]);
                }
                if holds(x) {
                    let end = reaches(&pause_l, 100.0, x).min(opens).min(100.0);
                    let mut t = x + STEP;
                    while t < end {
                        path.push([t, pause_l(t)]);
                        t += STEP;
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
            first_x(|t| y + k * (t - x) >= pause_l(t) - ON, x, opens.min(100.0))
                .unwrap_or(f64::INFINITY)
        } else {
            f64::INFINITY
        };
        let full = x + (100.0 - y) / k;
        let end = full
            .min(if hit >= x { hit } else { f64::INFINITY })
            .min(if holds(x) { opens } else { f64::INFINITY })
            .min(100.0);
        y = if end == full {
            100.0
        } else if end == hit {
            pause_l(end)
        } else {
            y + k * (end - x)
        };
        x = end;
        path.push([x, y]);
        if end == hit {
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

pub fn week_path(u: &Usage) -> Option<Zig> {
    zigzag(u)
}
