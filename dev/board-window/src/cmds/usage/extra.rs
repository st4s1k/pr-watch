// The extra usage of the account (Anthropic's answer, part `extra_usage`): what was spent this month and the monthly cap,
// both in dollars. Each fetch that shows a change is kept in usage/usage-extra.json, so the week chart can draw the line
// above 100 % (series.rs) and the figures can say it (figures.rs).
use super::{World, DAY, HOUR};
use serde_json::{json, Value};

/// The month's extra usage in dollars; the cap is none when the account sets none
#[derive(Clone, Debug, PartialEq)]
pub struct Extra {
    pub used: f64,
    pub limit: Option<f64>,
}

/// A reading: when (ms), what was used, the cap
pub type Reading = (i64, f64, Option<f64>);

impl Extra {
    const KEEP: i64 = 35 * DAY; // readings older than this go
    const SAME: i64 = HOUR; // an unchanged use is read again after this

    /// The extra usage the answer says; none when the part is missing, off, or has no spent sum. Anthropic says cents:
    /// `used_credits` and `monthly_limit` count in 10^`decimal_places`
    pub fn of(answer: &Value) -> Option<Extra> {
        let part = answer
            .get("extra_usage")
            .filter(|p| p["is_enabled"] == json!(true))?;
        let unit = 10f64.powi(part["decimal_places"].as_i64().unwrap_or(2) as i32);
        Some(Extra {
            used: part["used_credits"].as_f64()? / unit,
            limit: part["monthly_limit"].as_f64().map(|l| l / unit),
        })
    }

    /// As kept in the anchor file and read back by `from_kept`
    pub fn to_json(&self) -> Value {
        json!({"used": self.used, "limit": self.limit})
    }

    /// The extra usage a kept {used, limit} says; none for null or no `used`
    pub fn from_kept(v: &Value) -> Option<Extra> {
        Some(Extra {
            used: v["used"].as_f64()?,
            limit: v["limit"].as_f64(),
        })
    }

    /// The last live answer's extra usage (usage-anchor.json), as the plan is read
    pub fn last(w: &World) -> Option<Extra> {
        Extra::from_kept(&w.json(&w.usage("usage-anchor.json"))?["extra"])
    }

    /// The kept readings, oldest first
    pub fn readings(w: &World) -> Vec<Reading> {
        let list = w.json(&w.usage("usage-extra.json")).unwrap_or(Value::Null);
        let at = |r: &Value| {
            Some((
                w.moment(r["at"].as_str()?)?,
                r["used"].as_f64()?,
                r["limit"].as_f64(),
            ))
        };
        list.as_array()
            .map(|a| a.iter().filter_map(at).collect())
            .unwrap_or_default()
    }

    /// Keep this reading at `now` when the use changed or the last one is over an hour old; drop the ones over 35 days old.
    /// A fall (the month turned) is kept as read
    pub fn keep(w: &World, now_extra: &Extra, now: i64) {
        let mut all = Extra::readings(w);
        let same = all
            .last()
            .is_some_and(|(at, used, _)| *used == now_extra.used && now - at <= Extra::SAME);
        if !same {
            all.push((now, now_extra.used, now_extra.limit));
        }
        all.retain(|(at, ..)| now - at <= Extra::KEEP);
        let list: Vec<Value> = all
            .iter()
            .map(|(at, used, limit)| json!({"at": World::iso(*at), "used": used, "limit": limit}))
            .collect();
        w.put(&w.usage("usage-extra.json"), &Value::Array(list));
    }

    /// The line above 100 % from the moment the week was full to `now`, as [moment, y] and the cap: at each reading in
    /// between, the level before and then 100 + its use as % of the cap; the last level runs to `now`. None with no reading
    /// there or no cap on the last one
    pub fn course(readings: &[Reading], full: i64, now: i64) -> Option<(Vec<(i64, f64)>, f64)> {
        let inside: Vec<&Reading> = readings
            .iter()
            .filter(|(at, ..)| full < *at && *at <= now)
            .collect();
        let cap = inside.last()?.2.filter(|c| *c > 0.0)?;
        let mut line = vec![(full, 100.0)];
        for (at, used, _) in inside {
            let before = line[line.len() - 1].1;
            line.extend([(*at, before), (*at, 100.0 + used / cap * 100.0)]);
        }
        line.push((now, line[line.len() - 1].1));
        Some((line, cap))
    }
}

#[cfg(test)]
#[path = "tests/extra.rs"]
mod tests;
