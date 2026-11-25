// The usage gate's hold, as the gate itself writes it (state/gate-held.json; cmds/usage/pause.rs is its one writer): since when
// it holds, its week, when room comes ("" when the gate names no time) and when the gate looks again. Every card reads it here.
use super::holds::iso;
use jiff::{tz::TimeZone, Zoned};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A hold not looked at again this long after its `next_look` is no longer known to hold (nobody asked the gate since), seconds
const STALE: i64 = 120;

/// The usage gate's pause: when the room comes ("" when it names no time) and when the gate looks next
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct GatePause {
    pub until: String,
    pub next_look: String,
}

/// state/gate-held.json: every time is ISO words
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct GateHeld {
    pub since: String,
    pub week_reset: String,
    pub goes_on: String,
    pub next_look: String,
}

impl GateHeld {
    /// A time as a card says it: "17:30" today, else "Thu 17:30"; "" for none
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

    /// The seconds until room comes, while the file says the gate holds: 0 when it names no time; none when it holds nothing
    pub fn wait(v: &Value, now: &Zoned) -> Option<i64> {
        GateHeld::pause(v, now)?;
        let held: GateHeld = serde_json::from_value(v.clone()).ok()?;
        Some(iso(&held.goes_on).map_or(0, |at| {
            (at.as_second() - now.timestamp().as_second()).max(0)
        }))
    }

    /// The pause the file says now: none when the file is not one, its week is over, or nobody looked again within two minutes of
    /// its `next_look` (the gate is then not known to hold)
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
