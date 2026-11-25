// The week's falls (state/usage-refill.json): a Fable reset gives points back inside the week, so the week's % goes down
// while its reset time stays the same. The week never starts again (the maintainer, 2026-11-11: "this reset only resets
// fable's usage there's no full reset"). The file:
//   {"week_reset": ISO, "falls": [{"at": ISO, "before": 80.0, "after": 32.0, "estimate": true}]}
// `estimate` is left out when false: a level worked out from the logs, not read. The old form (one "at", no list) holds
// no fall.
use super::week::Reading;
use super::{World, MINUTE, WEEK};
use serde_json::{json, Map, Value};

/// One reset: when, and the week's % before and after it
#[derive(Clone, Debug, PartialEq)]
pub struct Fall {
    pub at: i64,
    pub before: f64,
    pub after: f64,
    pub estimate: bool,
}

/// This week's falls, by their moment
pub struct Falls(pub Vec<Fall>);

/// A piece of the week between two falls: the week climbs from `base` to `top` in it. `keep`: the share of the use
/// before it that the fall at its start left (1 for the week's first piece)
#[derive(Debug, PartialEq)]
pub struct Span {
    pub from: i64,
    pub to: i64,
    pub base: f64,
    pub top: f64,
    pub keep: f64,
}

const SAME: i64 = 5 * MINUTE; // the same fall seen again this soon is one fall: two runs may read at once

impl Falls {
    /// Whether the week fell from `was` to `week`: more than one point down (a live % is whole, and may dip by one)
    fn fell(was: f64, week: f64) -> bool {
        week < was - 1.0
    }

    /// The falls of the week that ends at `week_reset`; none with no file, another week's, or the old form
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

    /// The file's content for the week whose reset the reading says as `week_reset`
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

    /// Keep a fall: the `reading`'s week is more than a point under the `last` real reading's, with the same reset time.
    /// It joins this week's list (a new week starts a new list), with the level before, which the anchor is about to lose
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
        if falls
            .0
            .last()
            .is_some_and(|f| f.before == was && f.after == week && now - f.at < SAME)
        {
            return; // another run kept it a moment ago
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

    /// The points the falls gave back, added up
    pub fn back(&self) -> f64 {
        self.0.iter().map(|f| f.before - f.after).sum()
    }

    /// The falls after `begin`, up to `now`
    pub fn within(&self, begin: i64, now: i64) -> impl Iterator<Item = &Fall> {
        self.0.iter().filter(move |f| begin < f.at && f.at <= now)
    }

    /// The week from `begin` to `now`, cut at each fall: a fall ends its piece at the level before it and starts the next
    /// at the level after; the last piece ends at `now` with the week at `used`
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

    /// The pieces of the week that ends at `week_reset`, from its start to `now`, with the week at `used`
    pub fn week_spans(w: &World, used: f64, week_reset: i64, now: i64) -> Vec<Span> {
        Falls::read(w, week_reset).spans(used, week_reset - WEEK, now)
    }
}

#[cfg(test)]
#[path = "tests/falls.rs"]
mod tests;
