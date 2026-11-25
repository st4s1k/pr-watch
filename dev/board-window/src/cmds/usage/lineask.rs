// The line mode's asks (state/gate-line.json): since when each runner's build waits, by its lane, and when its wait ends, so one
// runner's go never cuts or restarts another's wait. An ask is kept while its wait runs, and a few minutes past its end (the
// runner looks again a minute after it); later it is forgotten: nobody looked, so the lane's next build is a new ask.
use super::World;
use serde_json::{json, Map, Value};

/// The line mode's asks, as the file keeps them
pub struct LineAsk;

impl LineAsk {
    const FILE: &'static str = "gate-line.json";
    const GRACE: i64 = 10 * 60 * 1000; // how long an ask outlives its wait's end, ms

    /// The file's live asks, by lane; none when it is not there or not asks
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

    /// One of an ask's times ("since", "back", "week_reset"), in ms
    fn time(w: &World, ask: &Value, key: &str) -> Option<i64> {
        w.moment(ask[key].as_str()?)
    }

    /// When the build of `lane` first asked in the week that ends at `reset`, in ms; none when it has no live ask for this week
    pub fn since(w: &World, lane: &str, reset: i64, now: i64) -> Option<i64> {
        let ask = Self::live(w, now).remove(lane)?;
        (ask["week_reset"] == World::iso(reset))
            .then(|| Self::time(w, &ask, "since"))
            .flatten()
    }

    /// The ask of `lane` after the gate's answer: kept from its first moment while it waits (`wait`: the week's reset and the
    /// wait's end, else none), taken away when it goes on; the other lanes' asks stay as they are. Back: the hold the board shows,
    /// the week's reset and the latest end of the asks still waiting; none when none waits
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
