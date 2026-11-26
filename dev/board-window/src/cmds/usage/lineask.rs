use super::World;
use serde_json::{json, Map, Value};

pub struct LineAsk;

impl LineAsk {
    const FILE: &'static str = "gate-line.json";
    const GRACE: i64 = 10 * 60 * 1000;

    fn live(w: &World, now: i64) -> Map<String, Value> {
        let mut all = w
            .json(&w.state(Self::FILE))
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        all.retain(|_, ask| {
            Self::time(w, ask, "back").is_some_and(|back| now <= back + Self::GRACE)
        });
        all
    }

    fn time(w: &World, ask: &Value, key: &str) -> Option<i64> {
        w.moment(ask[key].as_str()?)
    }

    pub fn since(w: &World, lane: &str, reset: i64, now: i64) -> Option<i64> {
        let ask = Self::live(w, now).remove(lane)?;
        (ask["week_reset"] == World::iso(reset))
            .then(|| Self::time(w, &ask, "since"))
            .flatten()
    }

    pub fn settle(
        w: &World,
        lane: &str,
        wait: Option<(i64, i64)>,
        now: i64,
    ) -> Option<(i64, Option<i64>)> {
        let mut all = Self::live(w, now);
        match wait {
            Some((reset, back)) => {
                let since = Self::since(w, lane, reset, now).unwrap_or(now);
                all.insert(lane.to_string(), json!({"since": World::iso(since), "week_reset": World::iso(reset), "back": World::iso(back)}));
            }
            None => {
                all.remove(lane);
            }
        }
        let hold = all
            .values()
            .filter_map(|ask| {
                Some((
                    Self::time(w, ask, "week_reset")?,
                    Self::time(w, ask, "back")?,
                ))
            })
            .filter(|(_, back)| *back > now)
            .max_by_key(|(_, back)| *back);
        w.put(&w.state(Self::FILE), &Value::Object(all));
        hold.map(|(reset, back)| (reset, Some(back)))
    }
}
