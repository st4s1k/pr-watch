use num_traits::ToPrimitive;
use prw_types::clock::{self, DAY};
use prw_types::whole::Whole;
use serde_json::{json, Value};

use crate::chartwords::{self, Cycle};
use crate::limits::{self, Limits};
use crate::share::Span;
use crate::words::UsageWords;
use crate::zigzag::{self, Lines, Point, Start, Turn, Zig};

const LOOK: f64 = 0.5;
const WEEK_SECS: f64 = 7.0 * 86_400.0;

pub struct Facts<'a> {
    pub limits: &'a Limits,
    pub week_reset: i64,
    pub points: &'a [(i64, f64)],
    pub now: i64,
    pub used: f64,
    pub one: f64,
    pub minutes: Option<f64>,
    pub running: f64,
    pub held: bool,
}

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
        (at - self.start).to_f64().unwrap_or_default() / WEEK_SECS * 100.0
    }

    fn at(&self, x: f64) -> i64 {
        self.start + Whole::of((x / 100.0 * WEEK_SECS).round())
    }

    fn line(&self, x: f64) -> f64 {
        limits::line_at(self.budget, x)
    }

    fn pause(&self, x: f64) -> f64 {
        if self.resume {
            self.line(x)
        } else {
            (self.line(x) - self.one).max(0.0)
        }
    }

    fn go_on(&self, x: f64) -> f64 {
        if self.resume {
            (self.line(x) - self.gap).max(0.0)
        } else {
            self.pause(x)
        }
    }

    fn curve(call: impl Fn(f64) -> f64) -> Vec<Point> {
        (0..=(100.0 / LOOK).to_i32().unwrap_or_default())
            .map(|step| {
                let x = f64::from(step) * LOOK;
                Point { x, y: call(x) }
            })
            .collect()
    }

    fn time(&self, x: f64, now: i64) -> String {
        UsageWords::at(self.at(x), now)
    }

    fn days(&self) -> Vec<Value> {
        let offset = clock::local_offset(self.start);
        let first = (self.start + offset).div_euclid(DAY);
        let mut found = vec![json!({"x": 0.0, "label": UsageWords::weekday(first)})];
        for n in 1..8 {
            let x = self.x(first * DAY - offset + n * DAY);
            if x < 100.0 {
                found.push(json!({"x": round(x), "label": UsageWords::weekday(first + n)}));
            }
        }
        found
    }
}

fn round(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn cut(points: &[Point], low: f64, high: f64) -> Vec<Point> {
    let mut found: Vec<Point> = Vec::new();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        for edge in [low, high] {
            if a.x < edge && edge < b.x {
                found.push(Point {
                    x: edge,
                    y: a.y + (b.y - a.y) * (edge - a.x) / (b.x - a.x),
                });
            }
        }
        for point in [a, b] {
            if (low..=high).contains(&point.x) && !found.contains(&point) {
                found.push(point);
            }
        }
    }
    found.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    found.dedup();
    found
}

fn scaled(points: &[Point], low: f64, high: f64) -> Vec<Value> {
    cut(points, low, high)
        .into_iter()
        .map(|point| json!([across(point.x, low, high), round(point.y)]))
        .collect()
}

fn across(x: f64, low: f64, high: f64) -> f64 {
    round((x - low) / (high - low) * 100.0)
}

fn hours_of_day() -> Vec<Value> {
    (0..24)
        .step_by(3)
        .map(|hour| json!({"x": round(f64::from(hour) / 24.0 * 100.0), "label": format!("{hour:02}")}))
        .collect()
}

fn y_ticks(low: f64, top: f64) -> (i64, i64, i64) {
    let step = [1, 2, 5, 10, 20, 50]
        .into_iter()
        .find(|step| (top - low) / f64::from(*step) <= 4.0)
        .unwrap_or(50);
    let bottom = Whole::of((low / f64::from(step)).floor()) * i64::from(step);
    let over = top - bottom.to_f64().unwrap_or_default();
    let rows = Whole::of(over / f64::from(step) - 1e-9) + 1;
    (bottom, bottom + i64::from(step) * rows, i64::from(step))
}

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

struct Drawn<'a> {
    week: &'a Week,
    series: Vec<Point>,
    zig: Option<Zig>,
    rings: Vec<(&'static str, f64, f64)>,
    out: Value,
    catch: Value,
}

#[derive(Clone, Copy)]
struct Window {
    low: f64,
    high: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Pick {
    Week,
    Day,
}

impl Drawn<'_> {
    fn view(&self, pick: Pick, window: Window, xticks: &[Value], texts: &[String]) -> Value {
        let Window { low, high } = window;
        let week = self.week;
        let budget = scaled(&Week::curve(|x| week.line(x)), low, high);
        let used = scaled(&self.series, low, high);
        let resume = week
            .resume
            .then(|| scaled(&Week::curve(|x| week.go_on(x)), low, high));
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
        let here = self
            .series
            .last()
            .copied()
            .unwrap_or(Point { x: 0.0, y: 0.0 });
        json!({
            "name": if pick == Pick::Week { "Week" } else { "Day" },
            "ymin": bottom, "ymax": ymax,
            "yticks": (bottom..=ymax).step_by(usize::try_from(step).unwrap_or(1)).collect::<Vec<_>>(),
            "xticks": xticks, "budget": budget, "used": used, "resume": resume, "zig": zig,
            "now": (low..=high).contains(&here.x).then(|| json!([across(here.x, low, high), round(here.y)])),
            "rings": self.rings.iter().filter(|(_, x, _)| (low..=high).contains(x))
                .map(|(kind, x, y)| json!({"x": across(*x, low, high), "y": round(*y), "kind": kind})).collect::<Vec<_>>(),
            "out": mark_in(&self.out, low, high), "catch": mark_in(&self.catch, low, high), "texts": texts,
        })
    }
}

impl Facts<'_> {
    pub fn chart(&self) -> Option<Value> {
        let (limits, now, used) = (self.limits, self.now, self.used);
        let budget = limits.week?;
        if self.points.len() < 2 || self.week_reset <= now {
            return None;
        }
        let week = Week {
            start: self.week_reset - Span::Week.length(),
            budget,
            resume: limits.resume,
            one: self.one,
            gap: limits.gap_for(budget),
            free: 100.0 - f64::from(limits::LAST_HOURS) * zigzag::HOUR,
        };
        let mut series: Vec<Point> = self
            .points
            .iter()
            .map(|(at, y)| Point {
                x: week.x(*at),
                y: *y,
            })
            .collect();
        series.push(Point {
            x: week.x(now),
            y: used,
        });
        let here = *series.last()?;
        let fits = used + self.running + self.one <= week.line(here.x);
        let rate = zigzag::usual_pace(&series);
        let zig = rate.map(|rate| {
            let held =
                self.held || (used + self.running > week.pause(here.x) && here.x < week.free);
            Zig::of(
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
        let caught = (used > week.line(here.x))
            .then(|| {
                Week::curve(|x| week.line(x))
                    .into_iter()
                    .find(|point| point.x > here.x && point.y >= used)
            })
            .flatten()
            .map(|point| point.x)
            .filter(|caught| out.is_none_or(|out| *caught <= out));
        let said = zig
            .as_ref()
            .map(|zig| Cycle::of(zig, |x| week.time(x, now)));
        let mut week_texts = Vec::new();
        if let (Some(x), Some(rate), Some(said)) = (out, rate, &said) {
            week_texts.push(said.out(&week.time(x, now), rate));
        }
        let catch_mark = caught.map(|x| json!({"x": x, "y": used, "time": week.time(x, now)}));
        if let Some(mark) = &catch_mark {
            week_texts.push(chartwords::catch(mark["time"].as_str().unwrap_or("")));
        }
        let mut day_texts: Vec<String> = said.iter().map(|said| said.day(week.resume)).collect();
        if !week.resume {
            day_texts.push(chartwords::room(fits, self.one, self.minutes));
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
        let today = Window {
            low: week.x(midnight).max(0.0),
            high: week.x(midnight + DAY).min(100.0),
        };
        let whole = Window {
            low: 0.0,
            high: 100.0,
        };
        Some(json!({
            "week": drawn.view(Pick::Week, whole, &week.days(), &week_texts),
            "day": drawn.view(Pick::Day, today, &hours_of_day(), &day_texts),
        }))
    }
}

#[cfg(test)]
#[path = "tests/chart.rs"]
mod tests;
