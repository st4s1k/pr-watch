use super::week::Reading;
use super::{World, MINUTE, WEEK};
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, PartialEq)]
pub struct Fall {
    pub at: i64,
    pub before: f64,
    pub after: f64,
    pub estimate: bool,
}

pub struct Falls(pub Vec<Fall>);

#[derive(Debug, PartialEq)]
pub struct Span {
    pub from: i64,
    pub to: i64,
    pub base: f64,
    pub top: f64,
    pub keep: f64,
}

const SAME: i64 = 5 * MINUTE;

impl Falls {
    fn fell(was: f64, week: f64) -> bool {
        week < was - 1.0
    }

    pub fn read(w: &World, week_reset: i64) -> Falls {
        let file = w.json(&w.state("usage-refill.json")).unwrap_or(Value::Null);
        if !Reading::same_reset(
            file["week_reset"].as_str().and_then(|t| w.moment(t)),
            Some(week_reset),
        ) {
            return Falls(vec![]);
        }
        let fall = |f: &Value| {
            Some(Fall {
                at: w.moment(f["at"].as_str()?)?,
                before: f["before"].as_f64()?,
                after: f["after"].as_f64()?,
                estimate: f["estimate"] == json!(true),
            })
        };
        let mut falls: Vec<Fall> = file["falls"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(fall)
            .collect();
        falls.sort_by_key(|f| f.at);
        Falls(falls)
    }

    fn text(&self, week_reset: &Value) -> Value {
        let fall = |f: &Fall| {
            let mut one = json!({"at": World::iso(f.at), "before": f.before, "after": f.after});
            if f.estimate {
                one["estimate"] = json!(true);
            }
            one
        };
        json!({"week_reset": week_reset, "falls": self.0.iter().map(fall).collect::<Vec<_>>()})
    }

    pub fn note(w: &World, reading: &Map<String, Value>, last: &Value, now: i64) {
        let (Some(week), Some(was)) = (
            reading.get("week").and_then(Value::as_f64),
            last["week"].as_f64(),
        ) else {
            return;
        };
        let at = |v: Option<&Value>| v.and_then(Value::as_str).and_then(|t| w.moment(t));
        let reset = at(reading.get("week_reset"));
        let Some(week_reset) = reset.filter(|_| {
            Reading::same_reset(reset, at(last.get("week_reset"))) && Falls::fell(was, week)
        }) else {
            return;
        };
        let mut falls = Falls::read(w, week_reset);
        if falls.0.last().is_some_and(|f| {
            (f.before - was).abs() < f64::EPSILON
                && (f.after - week).abs() < f64::EPSILON
                && now - f.at < SAME
        }) {
            return;
        }
        falls.0.push(Fall {
            at: now,
            before: was,
            after: week,
            estimate: false,
        });
        w.put(
            &w.state("usage-refill.json"),
            &falls.text(&reading["week_reset"]),
        );
    }

    pub fn back(&self) -> f64 {
        self.0.iter().map(|f| f.before - f.after).sum()
    }

    pub fn within(&self, begin: i64, now: i64) -> impl Iterator<Item = &Fall> {
        self.0.iter().filter(move |f| begin < f.at && f.at <= now)
    }

    pub fn spans(&self, used: f64, begin: i64, now: i64) -> Vec<Span> {
        let (mut spans, mut from, mut base, mut keep) = (vec![], begin, 0.0, 1.0);
        for f in self.within(begin, now) {
            spans.push(Span {
                from,
                to: f.at,
                base,
                top: f.before,
                keep,
            });
            (from, base, keep) = (
                f.at,
                f.after,
                if f.before > 0.0 {
                    f.after / f.before
                } else {
                    0.0
                },
            );
        }
        spans.push(Span {
            from,
            to: now,
            base,
            top: used,
            keep,
        });
        spans
    }

    pub fn week_spans(w: &World, used: f64, week_reset: i64, now: i64) -> Vec<Span> {
        Falls::read(w, week_reset).spans(used, week_reset - WEEK, now)
    }
}

#[cfg(test)]
#[path = "tests/falls.rs"]
mod tests;
