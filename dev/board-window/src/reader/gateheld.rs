use super::holds::iso;
use jiff::{tz::TimeZone, Zoned};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const STALE: i64 = 120;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct GatePause {
    pub until: String,
    pub next_look: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct GateHeld {
    pub since: String,
    pub week_reset: String,
    pub goes_on: String,
    pub next_look: String,
}

impl GateHeld {
    fn said(at: &str, now: &Zoned) -> String {
        let Some(t) = iso(at) else {
            return String::new();
        };
        let zoned = t.to_zoned(TimeZone::system());
        let today = zoned.strftime("%Y-%m-%d").to_string() == now.strftime("%Y-%m-%d").to_string();
        zoned
            .strftime(if today { "%H:%M" } else { "%a %H:%M" })
            .to_string()
    }

    pub fn wait(v: &Value, now: &Zoned) -> Option<i64> {
        GateHeld::pause(v, now)?;
        let held: GateHeld = serde_json::from_value(v.clone()).ok()?;
        Some(iso(&held.goes_on).map_or(0, |at| {
            (at.as_second() - now.timestamp().as_second()).max(0)
        }))
    }

    pub fn lasts(v: &Value, now: &Zoned) -> bool {
        let Ok(held) = serde_json::from_value::<GateHeld>(v.clone()) else {
            return false;
        };
        let at = now.timestamp().as_second();
        iso(&held.week_reset).is_some_and(|reset| reset.as_second() > at)
            && iso(&held.goes_on).is_none_or(|back| back.as_second() > at)
    }

    pub fn pause(v: &Value, now: &Zoned) -> Option<GatePause> {
        let held: GateHeld = serde_json::from_value(v.clone()).ok()?;
        let at = now.timestamp().as_second();
        if iso(&held.week_reset)?.as_second() <= at {
            return None;
        }
        if iso(&held.next_look).is_none_or(|look| look.as_second() + STALE <= at) {
            return None;
        }
        Some(GatePause {
            until: GateHeld::said(&held.goes_on, now),
            next_look: GateHeld::said(&held.next_look, now),
        })
    }
}
