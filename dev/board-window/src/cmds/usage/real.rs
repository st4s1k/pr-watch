// The live numbers /usage shows (from Anthropic, kept 5 min in usage-live.json), and the moment each whole % of the week
// went up: the first of the week's figure's sources (week.rs).
use super::extra::Extra;
use super::falls::Falls;
use super::week::Reading;
use super::{World, MINUTE};
use serde_json::{json, Map, Value};

/// A reading of /usage's numbers as the gate takes it: its dict, its week's % and reset, its resets read (none: no 5 h window)
pub struct Real {
    pub(super) raw: Map<String, Value>,
    pub(super) week: f64,
    pub(super) week_reset: i64,
}

impl Real {
    const KEPT: i64 = 5 * MINUTE; // a live reading is kept this long
    const NEAR: i64 = 10 * MINUTE; // two readings this close: the % went up about halfway between them

    fn num(v: &Value) -> Option<f64> {
        v.as_f64()
            .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
    }

    /// The numbers /usage shows, from Anthropic: {window, window_reset, week, week_reset}; none when they cannot be read
    fn fetched(w: &World) -> Option<Map<String, Value>> {
        let data = (w.fetch)().ok().filter(|d| !d.is_null())?;
        let (five, seven) = (
            data.get("five_hour")
                .filter(|f| f.as_object().is_some_and(|o| !o.is_empty())),
            data.get("seven_day")?,
        );
        let mut reading = Map::new();
        reading.insert(
            "window".into(),
            five.map_or(Value::Null, |f| {
                Real::num(&f["utilization"]).map_or(Value::Null, |n| json!(n))
            }),
        );
        reading.insert(
            "window_reset".into(),
            five.map_or(Value::Null, |f| f["resets_at"].clone()),
        );
        reading.insert("week".into(), json!(Real::num(seven.get("utilization")?)?));
        reading.insert("week_reset".into(), seven.get("resets_at")?.clone());
        reading.insert("plan".into(), (w.kind)().map_or(Value::Null, |k| json!(k)));
        reading.insert("five_hour".into(), json!(five.is_some()));
        reading.insert(
            "extra".into(),
            Extra::of(&data).map_or(Value::Null, |e| e.to_json()),
        );
        Some(reading)
    }

    /// A reading's dict as the gate takes it; none when it is not one
    fn of(w: &World, raw: &Value) -> Option<Real> {
        let raw = raw.as_object()?;
        let week_reset = w.moment(raw.get("week_reset")?.as_str().filter(|t| !t.is_empty())?)?;
        match raw.get("window_reset")? {
            Value::String(t) if !t.is_empty() && w.moment(t).is_none() => return None, // words it cannot read
            _ => {}
        }
        Some(Real {
            week: raw.get("week")?.as_f64()?,
            week_reset,
            raw: raw.clone(),
        })
    }

    /// When the week's whole % last went up, from the `last` real reading to this one, read `now`; null with no reading
    /// before, one it cannot read, or one of another week (its rises start afresh)
    fn rise(w: &World, last: &Value, reading: &Map<String, Value>, now: i64) -> Value {
        let at = |v: &Value, k: &str| v[k].as_str().and_then(|t| w.moment(t));
        if !Reading::same_reset(
            at(last, "week_reset"),
            at(&Value::Object(reading.clone()), "week_reset"),
        ) {
            return Value::Null;
        }
        let (Some(was), Some(week), Some(before)) = (
            last["week"].as_f64(),
            reading.get("week").and_then(Value::as_f64),
            at(last, "at"),
        ) else {
            return Value::Null;
        };
        let (was, week) = (was.floor(), week.floor());
        if week == was {
            return last.get("rose").cloned().unwrap_or(Value::Null);
        }
        if week < was {
            return Value::Null; // a new week, a fall, a dip
        }
        let up = if (0..=Real::NEAR).contains(&(now - before)) {
            before + (now - before) / 2
        } else {
            now
        };
        json!({"at": World::iso(up), "to": week as i64}) // a whole number, as the node run writes it
    }

    /// The real numbers /usage shows, kept 5 min in usage-live.json (the numbers only, never the token); none when they
    /// cannot be read (then the estimate is used)
    pub fn live(w: &World, now: i64) -> Option<Real> {
        let file = w.usage("usage-live.json");
        if let Some(kept) = w.json(&file) {
            let age = kept["at"]
                .as_str()
                .and_then(|t| w.moment(t))
                .map(|at| now - at);
            if let Some(real) = age
                .filter(|a| *a < Real::KEPT)
                .and_then(|_| Real::of(w, &kept))
            {
                return Some(real);
            }
        }
        let mut kept = Real::fetched(w)?;
        kept.insert("at".into(), json!(World::iso(now)));
        if let Some(extra) = Extra::from_kept(&kept["extra"]) {
            Extra::keep(w, &extra, now);
        }
        let last = w.json(&w.usage("usage-anchor.json")).unwrap_or(Value::Null);
        Falls::note(w, &kept, &last, now); // before the anchor moves on: both compare with it
        let rose = Real::rise(w, &last, &kept, now);
        kept.insert("rose".into(), rose);
        let kept = Value::Object(kept);
        w.put(&file, &kept);
        w.put(&w.usage("usage-anchor.json"), &kept);
        Real::of(w, &kept)
    }
}
