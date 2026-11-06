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

pub fn zigzag(start: &Start, lines: &Lines) -> Zig {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A point every 15 minutes (0.1488 % of the week), `rates` % of the week an hour between them.
    fn steps(rates: &[f64]) -> Vec<Point> {
        let quarter = HOUR / 4.0;
        let mut points = vec![(0.0, 0.0)];
        for rate in rates {
            let last = *points.last().unwrap();
            points.push((last.0 + quarter, last.1 + rate / 4.0));
        }
        points
    }

    #[test]
    fn the_usual_pace_is_the_median_of_the_steps_with_use() {
        let pace = usual_pace(&steps(&[2.0, 0.0, 4.0, 8.0, 0.0]));
        assert!((pace.unwrap() - 4.0).abs() < 1e-9, "{pace:?}");
        assert_eq!(usual_pace(&steps(&[0.0, 0.0])), None, "no use, no pace");
        assert_eq!(usual_pace(&[(0.0, 0.0)]), None);
    }

    #[test]
    fn the_last_short_step_to_now_is_left_out() {
        let mut points = steps(&[4.0, 4.0, 4.0]);
        let last = *points.last().unwrap();
        points.push((last.0 + HOUR / 60.0, last.1 + 40.0)); // a minute, a big jump
        let pace = usual_pace(&points).unwrap();
        assert!((pace - 4.0).abs() < 1e-9, "{pace}");
    }

    /// The pause line rises 0.1 % per % of the week from 10, the go-on line a point under it; nothing holds from 90.
    fn climbing(start: Start, budget: f64) -> Zig {
        zigzag(
            &start,
            &Lines {
                pause: &|x| 10.0 + x * 0.1,
                go_on: &|x| 9.0 + x * 0.1,
                budget,
                free_from: 90.0,
            },
        )
    }

    fn start(held: bool, rides: bool) -> Start {
        // k = 1: a % of the week used per % of its time
        Start {
            at: (0.0, 0.0),
            rate: HOUR,
            held,
            rides,
        }
    }

    #[test]
    fn it_climbs_to_the_pause_line_waits_for_the_go_on_line_and_climbs_again() {
        let zig = climbing(start(false, false), 100.0);
        let turns: Vec<Turn> = zig.turns.iter().map(|turn| turn.0).collect();
        assert_eq!(&turns[..3], [Turn::Pause, Turn::GoOn, Turn::Pause]);
        // up from 0 at k = 1 meets 10 + 0.1x at x = 11.1; the go-on line (9 + 0.1x) is at 11.1 when x = 21.1
        assert!((zig.turns[0].1 - 11.11).abs() < 0.1, "{:?}", zig.turns);
        assert!((zig.turns[1].1 - 21.11).abs() < 0.1, "{:?}", zig.turns);
        assert_eq!(zig.out, None, "the lines hold it under the budget");
    }

    #[test]
    fn in_the_last_hours_nothing_holds_it_and_it_climbs_to_the_budget() {
        let zig = climbing(start(false, false), 25.0);
        let out = zig.out.expect("the week runs out");
        assert!(out >= 90.0, "{out}");
        assert_eq!(zig.path.last().copied(), Some((out, 25.0)));
        assert!(zig.turns.iter().all(|turn| turn.1 < 90.0));
    }

    #[test]
    fn with_the_resume_row_off_it_rides_the_pause_line_with_no_turn() {
        let zig = climbing(start(false, true), 100.0);
        assert_eq!(zig.turns.len(), 1, "{:?}", zig.turns);
        assert_eq!(zig.turns[0].0, Turn::Pause);
        // once on the line it follows it: a point every 0.5 % of the week
        let after: Vec<&Point> = zig
            .path
            .iter()
            .filter(|p| p.0 > 12.0 && p.0 < 80.0)
            .collect();
        assert!(
            after
                .iter()
                .all(|p| (p.1 - (10.0 + p.0 * 0.1)).abs() < 1e-6),
            "{after:?}"
        );
        assert!(after.len() > 100, "{}", after.len());
    }

    #[test]
    fn a_path_held_now_waits_until_the_go_on_line_reaches_it() {
        let held = zigzag(
            &Start {
                at: (0.0, 12.0),
                rate: HOUR,
                held: true,
                rides: false,
            },
            &Lines {
                pause: &|x| 10.0 + x * 0.1,
                go_on: &|x| 9.0 + x * 0.1,
                budget: 100.0,
                free_from: 90.0,
            },
        );
        // 9 + 0.1x = 12 at x = 30
        assert_eq!(held.turns[0].0, Turn::GoOn);
        assert!((held.turns[0].1 - 30.0).abs() < 0.1, "{:?}", held.turns);
    }
}
