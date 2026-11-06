//! The Usage chart as numbers for the page to draw: PR Watch's use of the week against its week budget, in two views,
//! the week and the day (from this Mac's midnight). Each view's x is 0 to 100 across it and y is in % of the week used;
//! its lines are the budget line, the go-on line (the resume row's, when on), the use so far, and the zig-zag from now at
//! PR Watch's usual pace (`zigzag`), with where the week runs out and where the budget line catches up with the use if
//! nothing more is used. The words under it are said here (`chartwords`).
use prw_core::clock::{self, DAY};
use serde_json::{json, Value};

use crate::limits::{self, Limits};
use crate::share::Span;
use crate::zigzag::{self, Lines, Point, Start, Turn, Zig};
use crate::{chartwords, words};

/// The week's last hours, where the shares hold nothing.
const FREE_HOURS: f64 = 12.0;
/// x between two points of a line, in % of the week's time.
const LOOK: f64 = 0.5;
const WEEK_SECS: f64 = 7.0 * 86_400.0;

/// What the chart is made of.
pub struct Facts<'a> {
    pub limits: &'a Limits,
    pub week_reset: i64,
    /// PR Watch's use at the points kept, (when, % of the week).
    pub points: &'a [(i64, f64)],
    pub now: i64,
    /// PR Watch's use now, in % of the week.
    pub used: f64,
    /// What one more pass costs, in % of the week; how long one takes, in minutes.
    pub one: f64,
    pub minutes: Option<f64>,
    /// What the running ones still cost, in % of the week.
    pub running: f64,
    /// A limit holds a pass now.
    pub held: bool,
}

/// The week the chart is of: its start, the budget and the gap, and what one more pass costs.
struct Week {
    start: i64,
    budget: f64,
    resume: bool,
    one: f64,
    gap: f64,
    free: f64,
}

impl Week {
    fn x(&self, at: i64) -> f64 {
        (at - self.start) as f64 / WEEK_SECS * 100.0
    }

    fn at(&self, x: f64) -> i64 {
        self.start + (x / 100.0 * WEEK_SECS).round() as i64
    }

    /// The budget line at x.
    fn line(&self, x: f64) -> f64 {
        limits::line_at(self.budget, x)
    }

    /// Where a pass is held: the budget line (the resume row on), else the line less one more pass.
    fn pause(&self, x: f64) -> f64 {
        if self.resume {
            self.line(x)
        } else {
            (self.line(x) - self.one).max(0.0)
        }
    }

    /// Where a held pass goes on: the resume line; with the row off, as soon as the pause line is over the use.
    fn go_on(&self, x: f64) -> f64 {
        if self.resume {
            (self.line(x) - self.gap).max(0.0)
        } else {
            self.pause(x)
        }
    }

    fn curve(&self, call: impl Fn(f64) -> f64) -> Vec<Point> {
        (0..=(100.0 / LOOK) as i32)
            .map(|step| {
                let x = f64::from(step) * LOOK;
                (x, call(x))
            })
            .collect()
    }

    /// The time of an x, as the page says it.
    fn time(&self, x: f64, now: i64) -> String {
        words::at(self.at(x), now)
    }

    /// The days as the row under the week names them: the week's start, then each midnight of this Mac.
    fn days(&self) -> Vec<Value> {
        let offset = clock::local_offset(self.start);
        let first = (self.start + offset).div_euclid(DAY);
        let mut found = vec![json!({"x": 0.0, "label": words::weekday(first)})];
        for n in 1..8 {
            let x = self.x(first * DAY - offset + n * DAY);
            if x < 100.0 {
                found.push(json!({"x": round(x), "label": words::weekday(first + n)}));
            }
        }
        found
    }
}

fn round(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// The part of the path `points` from x `low` to `high`, with the points where it crosses them.
fn cut(points: &[Point], low: f64, high: f64) -> Vec<Point> {
    let mut found: Vec<Point> = Vec::new();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        for edge in [low, high] {
            if a.0 < edge && edge < b.0 {
                found.push((edge, a.1 + (b.1 - a.1) * (edge - a.0) / (b.0 - a.0)));
            }
        }
        for point in [a, b] {
            if (low..=high).contains(&point.0) && !found.contains(&point) {
                found.push(point);
            }
        }
    }
    found.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    found.dedup();
    found
}

/// `points` cut to x `low` to `high` and drawn 0 to 100 across it.
fn scaled(points: &[Point], low: f64, high: f64) -> Vec<Value> {
    cut(points, low, high)
        .into_iter()
        .map(|(x, y)| json!([across(x, low, high), round(y)]))
        .collect()
}

fn across(x: f64, low: f64, high: f64) -> f64 {
    round((x - low) / (high - low) * 100.0)
}

/// The hours as the row under the day names them, every 3 hours.
fn hours_of_day() -> Vec<Value> {
    (0..24)
        .step_by(3)
        .map(|hour| json!({"x": round(f64::from(hour) / 24.0 * 100.0), "label": format!("{hour:02}")}))
        .collect()
}

/// The ticks of the y row: whole steps of 1, 2, 5, 10, 20 or 50 from `low` to `top`, at most four of them.
fn y_ticks(low: f64, top: f64) -> (i64, i64, i64) {
    let step = [1, 2, 5, 10, 20, 50]
        .into_iter()
        .find(|step| (top - low) / f64::from(*step) <= 4.0)
        .unwrap_or(50);
    let bottom = (low / f64::from(step)).floor() as i64 * i64::from(step);
    let rows = ((top - bottom as f64) / f64::from(step) - 1e-9) as i64 + 1;
    (bottom, bottom + i64::from(step) * rows, i64::from(step))
}

/// Where a mark of the week lies in the window, or null outside it.
fn mark_in(mark: &Value, low: f64, high: f64) -> Value {
    match mark["x"].as_f64() {
        Some(x) if (low..=high).contains(&x) => {
            let mut inside = mark.clone();
            inside["x"] = json!(across(x, low, high));
            inside
        }
        _ => Value::Null,
    }
}

/// What the views share: the use so far, the path from now and its marks.
struct Drawn<'a> {
    week: &'a Week,
    series: Vec<Point>,
    zig: Option<Zig>,
    rings: Vec<(&'static str, f64, f64)>,
    out: Value,
    catch: Value,
}

#[derive(Clone, Copy, PartialEq)]
enum Pick {
    Week,
    Day,
}

impl Drawn<'_> {
    /// One view: the lines cut to `window` (x from, to; 0, 100 for the week) and drawn 0 to 100 across it.
    fn view(&self, pick: Pick, window: (f64, f64), xticks: Vec<Value>, texts: &[String]) -> Value {
        let (low, high) = window;
        let week = self.week;
        let budget = scaled(&week.curve(|x| week.line(x)), low, high);
        let used = scaled(&self.series, low, high);
        let resume = week
            .resume
            .then(|| scaled(&week.curve(|x| week.go_on(x)), low, high));
        let zig = self.zig.as_ref().map(|zig| scaled(&zig.path, low, high));
        let shown: Vec<f64> = [Some(&budget), Some(&used), resume.as_ref(), zig.as_ref()]
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|point| point[1].as_f64())
            .collect();
        let floor = if pick == Pick::Week {
            0.0
        } else {
            shown.iter().copied().fold(f64::INFINITY, f64::min)
        };
        let floor = if floor.is_finite() { floor } else { 0.0 };
        let top = shown
            .iter()
            .copied()
            .chain([if pick == Pick::Week { week.budget } else { 0.0 }])
            .fold(f64::NEG_INFINITY, f64::max);
        let (bottom, ymax, step) = y_ticks(floor, top);
        let here = self.series.last().copied().unwrap_or((0.0, 0.0));
        json!({
            "name": if pick == Pick::Week { "Week" } else { "Day" },
            "ymin": bottom, "ymax": ymax,
            "yticks": (bottom..=ymax).step_by(step as usize).collect::<Vec<_>>(),
            "xticks": xticks, "budget": budget, "used": used, "resume": resume, "zig": zig,
            "now": (low..=high).contains(&here.0).then(|| json!([across(here.0, low, high), round(here.1)])),
            "rings": self.rings.iter().filter(|(_, x, _)| (low..=high).contains(x))
                .map(|(kind, x, y)| json!({"x": across(*x, low, high), "y": round(*y), "kind": kind})).collect::<Vec<_>>(),
            "out": mark_in(&self.out, low, high), "catch": mark_in(&self.catch, low, high), "texts": texts,
        })
    }
}

/// The chart's two views, or None without a week budget, two points kept, or a week still ahead.
pub fn build(facts: &Facts) -> Option<Value> {
    let (limits, now, used) = (facts.limits, facts.now, facts.used);
    let budget = limits.week?;
    if facts.points.len() < 2 || facts.week_reset <= now {
        return None;
    }
    let week = Week {
        start: facts.week_reset - Span::Week.length(),
        budget,
        resume: limits.resume,
        one: facts.one,
        gap: limits
            .gap
            .filter(|gap| *gap > 0.0)
            .unwrap_or_else(|| limits::default_gap(budget)),
        free: 100.0 - FREE_HOURS * zigzag::HOUR,
    };
    let mut series: Vec<Point> = facts
        .points
        .iter()
        .map(|(at, y)| (week.x(*at), *y))
        .collect();
    series.push((week.x(now), used));
    let here = *series.last()?;
    let fits = used + facts.running + facts.one <= week.line(here.0);
    let rate = zigzag::usual_pace(&series);
    let zig = rate.map(|rate| {
        let held = facts.held || (used + facts.running > week.pause(here.0) && here.0 < week.free);
        zigzag::zigzag(
            &Start {
                at: here,
                rate,
                held,
                rides: !week.resume,
            },
            &Lines {
                pause: &|x| week.pause(x),
                go_on: &|x| week.go_on(x),
                budget,
                free_from: week.free,
            },
        )
    });
    let out = zig.as_ref().and_then(|zig| zig.out);
    let caught = (used > week.line(here.0))
        .then(|| {
            week.curve(|x| week.line(x))
                .into_iter()
                .find(|(x, line)| *x > here.0 && *line >= used)
        })
        .flatten()
        .map(|(x, _)| x)
        .filter(|caught| out.is_none_or(|out| *caught <= out));
    let said = zig
        .as_ref()
        .map(|zig| chartwords::cycle(zig, |x| week.time(x, now)));
    let mut week_texts = Vec::new();
    if let (Some(x), Some(rate), Some(said)) = (out, rate, &said) {
        week_texts.push(chartwords::out(&week.time(x, now), rate, said));
    }
    let catch_mark = caught.map(|x| json!({"x": x, "y": used, "time": week.time(x, now)}));
    if let Some(mark) = &catch_mark {
        week_texts.push(chartwords::catch(mark["time"].as_str().unwrap_or("")));
    }
    let mut day_texts: Vec<String> = said
        .iter()
        .map(|said| chartwords::day(said, week.resume))
        .collect();
    if !week.resume {
        day_texts.push(chartwords::room(fits, facts.one, facts.minutes));
    }
    let drawn = Drawn {
        week: &week,
        rings: zig
            .iter()
            .flat_map(|zig| zig.turns.iter())
            .map(|(turn, x)| match turn {
                Turn::Pause => ("pause", *x, week.pause(*x)),
                Turn::GoOn => ("go on", *x, week.go_on(*x)),
            })
            .collect(),
        out: out.map_or(Value::Null, |x| json!({"x": x, "time": week.time(x, now)})),
        catch: catch_mark.unwrap_or(Value::Null),
        series,
        zig,
    };
    let offset = clock::local_offset(now);
    let midnight = (now + offset).div_euclid(DAY) * DAY - offset;
    let window = (week.x(midnight).max(0.0), week.x(midnight + DAY).min(100.0));
    Some(json!({
        "week": drawn.view(Pick::Week, (0.0, 100.0), week.days(), &week_texts),
        "day": drawn.view(Pick::Day, window, hours_of_day(), &day_texts),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_cut_to_a_window_with_the_points_where_it_crosses_it() {
        let path = [(0.0, 0.0), (10.0, 10.0), (20.0, 10.0)];
        assert_eq!(
            cut(&path, 5.0, 15.0),
            [(5.0, 5.0), (10.0, 10.0), (15.0, 10.0)]
        );
        assert_eq!(cut(&path, 30.0, 40.0), []);
        assert_eq!(cut(&path[..1], 0.0, 100.0), [], "one point is no path");
    }

    #[test]
    fn the_y_row_is_whole_steps_of_at_most_four() {
        assert_eq!(y_ticks(0.0, 20.0), (0, 20, 5));
        assert_eq!(y_ticks(0.66, 14.29), (0, 15, 5));
        assert_eq!(y_ticks(0.0, 3.5), (0, 4, 1));
        assert_eq!(y_ticks(0.0, 100.0), (0, 100, 50));
        assert_eq!(y_ticks(6.0, 14.0), (6, 14, 2));
    }

    fn facts<'a>(limits: &'a Limits, points: &'a [(i64, f64)]) -> Facts<'a> {
        Facts {
            limits,
            week_reset: 7 * 86_400,
            points,
            now: 3 * 86_400,
            used: 2.0,
            one: 0.5,
            minutes: None,
            running: 0.0,
            held: false,
        }
    }

    #[test]
    fn there_is_no_chart_without_a_budget_two_points_or_a_week_ahead() {
        let on = Limits {
            week: Some(20.0),
            ..Limits::default()
        };
        let points = [(86_400 * 2, 1.0), (86_400 * 2 + 900, 1.5)];
        assert!(build(&facts(&on, &points)).is_some());
        assert!(
            build(&facts(&Limits::default(), &points)).is_none(),
            "no budget"
        );
        assert!(build(&facts(&on, &points[..1])).is_none(), "one point");
        let past = Facts {
            now: 8 * 86_400,
            ..facts(&on, &points)
        };
        assert!(build(&past).is_none(), "the week has reset");
    }
}
