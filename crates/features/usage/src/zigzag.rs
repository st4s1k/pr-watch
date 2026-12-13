use prw_types::whole::Whole;

use crate::limits::WEEK_HOURS;

pub const HOUR: f64 = 100.0 / WEEK_HOURS;
const IN_USE: f64 = 0.01;
const STEP: f64 = 0.05;
const ON: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

fn median(mut numbers: Vec<f64>) -> Option<f64> {
    numbers.sort_by(f64::total_cmp);
    let middle = numbers.len() / 2;
    match numbers.len() {
        0 => None,
        len if len % 2 == 1 => Some(numbers[middle]),
        _ => Some(f64::midpoint(numbers[middle - 1], numbers[middle])),
    }
}

pub fn usual_pace(points: &[Point]) -> Option<f64> {
    let steps: Vec<Point> = points
        .windows(2)
        .map(|pair| Point {
            x: pair[1].x - pair[0].x,
            y: pair[1].y - pair[0].y,
        })
        .collect();
    let usual = median(steps.iter().map(|step| step.x).collect()).unwrap_or(0.0);
    median(
        steps
            .iter()
            .filter(|step| step.x > usual / 2.0)
            .map(|step| step.y / (step.x / HOUR))
            .filter(|rate| *rate > IN_USE)
            .collect(),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Pause,
    GoOn,
}

pub struct Lines<'a> {
    pub pause: &'a dyn Fn(f64) -> f64,
    pub go_on: &'a dyn Fn(f64) -> f64,
    pub budget: f64,
    pub free_from: f64,
}

pub struct Start {
    pub at: Point,
    pub rate: f64,
    pub held: bool,
    pub rides: bool,
}

pub struct Zig {
    pub path: Vec<Point>,
    pub out: Option<f64>,
    pub turns: Vec<(Turn, f64)>,
}

impl Zig {
    pub fn of(start: &Start, lines: &Lines) -> Zig {
        let k = start.rate / HOUR;
        let (mut x, mut y) = (start.at.x, start.at.y);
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
                        y = line;
                        if Whole::of((x / STEP).round()) % 10 == 0 {
                            path.push(Point { x, y });
                        }
                    }
                } else if y <= (lines.go_on)(x) + ON {
                    held = false;
                    path.push(Point { x, y });
                    turns.push((Turn::GoOn, x));
                }
                continue;
            }
            y += k * STEP;
            if x < lines.free_from && y >= (lines.pause)(x) - ON {
                y = (lines.pause)(x);
                held = true;
                path.push(Point { x, y });
                turns.push((Turn::Pause, x));
            }
        }
        let out = if y >= lines.budget - ON {
            path.push(Point { x, y: lines.budget });
            Some(x)
        } else {
            if path.last().is_some_and(|last| last.x < x) {
                path.push(Point { x, y });
            }
            None
        };
        Zig { path, out, turns }
    }
}

#[cfg(test)]
#[path = "tests/zigzag.rs"]
mod tests;
