//! Where PR Watch's week goes from now if its passes keep coming at their usual pace (the Usage chart): it climbs to the
//! pause line, waits there for the go-on line, climbs again; in the week's last 12 hours nothing holds it. Where it
//! reaches the whole budget is where the week runs out. x in % of the week's time, y in % of the week used. Pure.

/// An hour, in % of the week's time.
pub const HOUR: f64 = 100.0 / 168.0;
/// A step that used less, in % of the week an hour, is an idle one.
const IN_USE: f64 = 0.01;
/// x between two looks, in % of the week's time (5 minutes).
const STEP: f64 = 0.05;
const ON: f64 = 1e-9;

pub type Point = (f64, f64);

/// The middle one, or the mean of the middle two; None with none.
fn median(mut numbers: Vec<f64>) -> Option<f64> {
    numbers.sort_by(f64::total_cmp);
    let middle = numbers.len() / 2;
    match numbers.len() {
        0 => None,
        len if len % 2 == 1 => Some(numbers[middle]),
        _ => Some((numbers[middle - 1] + numbers[middle]) / 2.0),
    }
}

/// The median of the 15-minute steps with use, in % of the week an hour; None with none. A step shorter than half the
/// usual one (the last, to now) is left out.
pub fn usual_pace(points: &[Point]) -> Option<f64> {
    let steps: Vec<(f64, f64)> = points
        .windows(2)
        .map(|pair| (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1))
        .collect();
    let usual = median(steps.iter().map(|step| step.0).collect()).unwrap_or(0.0);
    median(
        steps
            .iter()
            .filter(|step| step.0 > usual / 2.0)
            .map(|step| step.1 / (step.0 / HOUR))
            .filter(|rate| *rate > IN_USE)
            .collect(),
    )
}

/// A turn of the path: passes pause at the pause line, or go on from the go-on line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Pause,
    GoOn,
}

/// The lines the path keeps to; the go-on line is under or on the pause line.
pub struct Lines<'a> {
    pub pause: &'a dyn Fn(f64) -> f64,
    pub go_on: &'a dyn Fn(f64) -> f64,
    pub budget: f64,
    /// x from where nothing holds.
    pub free_from: f64,
}

/// Where the path starts and how it goes.
pub struct Start {
    pub at: Point,
    /// % of the week an hour.
    pub rate: f64,
    /// Waiting now.
    pub held: bool,
    /// No go-on line of its own (the resume row off): once on the pause line it follows it, no turns.
    pub rides: bool,
}

/// The path from the start: its turns as points, `out` (x where it reaches the budget, else None) and each turn.
pub struct Zig {
    pub path: Vec<Point>,
    pub out: Option<f64>,
    pub turns: Vec<(Turn, f64)>,
}

impl Zig {
    /// The path from `start` between `lines`.
    pub fn of(start: &Start, lines: &Lines) -> Zig {
        let k = start.rate / HOUR; // % used per % of time
        let (mut x, mut y) = start.at;
        let (mut held, mut path, mut turns) = (start.held, vec![start.at], Vec::new());
        while x < 100.0 && y < lines.budget - ON {
            x = (x + STEP).min(100.0);
            if x >= lines.free_from {
                held = false;
            }
            if held {
                if start.rides {
                    let line = (lines.pause)(x);
                    if line >= y - ON {
                        y = line; // on the line, or flat until it rises to the use
                        if (x / STEP).round() as i64 % 10 == 0 {
                            path.push((x, y));
                        }
                    }
                } else if y <= (lines.go_on)(x) + ON {
                    held = false;
                    path.push((x, y));
                    turns.push((Turn::GoOn, x));
                }
                continue;
            }
            y += k * STEP;
            if x < lines.free_from && y >= (lines.pause)(x) - ON {
                y = (lines.pause)(x);
                held = true;
                path.push((x, y));
                turns.push((Turn::Pause, x));
            }
        }
        let out = if y >= lines.budget - ON {
            path.push((x, lines.budget));
            Some(x)
        } else {
            if path.last().is_some_and(|last| last.0 < x) {
                path.push((x, y));
            }
            None
        };
        Zig { path, out, turns }
    }
}

#[cfg(test)]
#[path = "tests/zigzag.rs"]
mod tests;
