// The holds, read from and written to state/holds.json (it was devboard/hooks/reader/holds.ts's parseHolds, held, heldWords
// and oldNames, and setHold and setWait in runner/ts/control.ts). One writer, under one lock:
// `holds.json.lock.d` (cmds/files.rs update_record), so two at once keep both. Only holds.json is read
// here, but the hold files of before 2026-10-27 (PAUSED, STOP-*, .off-*) are taken away with their hold, and `restart` still counts them.
use crate::cmds::files::update_record;
use crate::reader::doctors::LANES;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// The top Pause, in `paused`
pub const ALL: &str = "all";
/// The watchdog is no lane, but it can be switched off: its key in `waiting`
pub const WATCHDOG_KEY: &str = "watchdog";
const WATCHDOG_TMUX: &str = "pr-watch-watchdog";
pub(crate) use crate::reader::holds::OFF_WHY; // what a loop switched off waits for (the board reads these words)
const RUNNERS: usize = 5;

/// The three kinds of hold, as holds.json names them
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// By you, stops now, goes on at Resume: lane id or `all` → since when
    Paused,
    /// By you after this item, or by a rule: lane id → {at, why}
    Stopped,
    /// By a rule, with its reason: lane id (or `watchdog`) → why
    Waiting,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Paused => "paused",
            Kind::Stopped => "stopped",
            Kind::Waiting => "waiting",
        }
    }

    /// The old files that said this hold (`moved`: they are named by the ids), to take away with it
    pub fn old_names(self, key: &str, moved: bool) -> Vec<String> {
        match self {
            Kind::Paused if key == ALL => vec!["PAUSED".into()],
            Kind::Paused => LANES
                .iter()
                .filter(|l| l.0 == key)
                .map(|l| format!("PAUSED-{}", if moved { l.0 } else { l.1 }))
                .collect(),
            Kind::Stopped => LANES
                .iter()
                .take(RUNNERS)
                .filter(|l| l.0 == key)
                .map(|l| {
                    if l.0 == "app" {
                        "STOP".to_string()
                    } else {
                        format!("STOP-{}", l.1)
                    }
                })
                .collect(),
            Kind::Waiting if key == WATCHDOG_KEY => vec![format!(".off-{WATCHDOG_TMUX}")],
            Kind::Waiting => LANES
                .iter()
                .filter(|l| l.0 == key)
                .map(|l| format!(".off-{}", l.4))
                .collect(),
        }
    }
}

/// holds.json as read: what is not shaped right is left out
#[derive(Clone, Default, Debug)]
pub struct Holds {
    pub paused: BTreeMap<String, String>,
    pub stopped: BTreeMap<String, Stop>,
    pub waiting: BTreeMap<String, String>,
}

/// A stop after the item: when, and why ("" when you stopped it, else the rule)
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub at: String,
    pub why: String,
}

impl Holds {
    fn texts(value: Option<&Value>) -> BTreeMap<String, String> {
        let Some(Value::Object(map)) = value else {
            return BTreeMap::new();
        };
        map.iter()
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
            .collect()
    }

    /// holds.json's text as holds
    pub fn parse(text: &str) -> Holds {
        let json: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let stopped = match json.get("stopped") {
            Some(Value::Object(map)) => map
                .iter()
                .map(|(k, v)| {
                    let text =
                        |key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_string();
                    (
                        k.clone(),
                        Stop {
                            at: text("at"),
                            why: text("why"),
                        },
                    )
                })
                .collect(),
            _ => BTreeMap::new(),
        };
        Holds {
            paused: Self::texts(json.get("paused")),
            stopped,
            waiting: Self::texts(json.get("waiting")),
        }
    }

    /// The holds now, from state/holds.json
    pub fn read(state: &Path) -> Holds {
        Self::parse(&std::fs::read_to_string(state.join("holds.json")).unwrap_or_default())
    }

    /// Held, by whom, why. `stopped`: the board's Stop is on (state/STOPPED is there). The order: the Stop of everything, the
    /// lane's own stop, a Pause (the top one holds the runners; the tests job only its own), a wait, else running
    pub fn held(&self, stopped: bool, lane: &str) -> Held {
        let is_runner = LANES.iter().take(RUNNERS).any(|l| l.0 == lane);
        let held = |held, by_you, why: &str| Held {
            held,
            by_you,
            why: why.to_string(),
        };
        if stopped {
            return held("stopped", true, "");
        }
        if let Some(stop) = self.stopped.get(lane) {
            return held("stopped", stop.why.is_empty(), &stop.why);
        }
        if (is_runner && self.paused.contains_key(ALL)) || self.paused.contains_key(lane) {
            return held("paused", true, "");
        }
        match self.waiting.get(lane) {
            Some(why) => held("waiting", false, why),
            None => held("running", false, ""),
        }
    }

    /// The one writer of the holds, under a lock: `key` is a lane id, `all` for the top Pause, `watchdog` for the watchdog;
    /// `value` Null takes the hold away, and the old file that said it too. Nothing changes: nothing is written
    pub fn set(state: &Path, kind: Kind, key: &str, value: &Value) {
        let old = kind.old_names(key, state.join(".lane-ids").exists());
        let now: Option<Value> = match kind {
            Kind::Paused => Self::read(state).paused.get(key).map(|v| json!(v)),
            Kind::Waiting => Self::read(state).waiting.get(key).map(|v| json!(v)),
            Kind::Stopped => Self::read(state)
                .stopped
                .get(key)
                .map(|s| json!({"at": s.at, "why": s.why})),
        };
        let away = value.is_null();
        let drop_old = || {
            for name in &old {
                let _ = std::fs::remove_file(state.join(name));
            }
        };
        if away {
            drop_old(); // an old file that says it goes too, though holds.json does not
        }
        if (away && now.is_none()) || now.as_ref() == Some(value) {
            return;
        }
        let _ = update_record(&state.join("holds.json"), |record| {
            let part = record
                .entry(kind.name())
                .or_insert_with(|| Value::Object(Map::new()));
            if !part.is_object() {
                *part = Value::Object(Map::new());
            }
            let part = part.as_object_mut().expect("made an object above");
            if away {
                part.remove(key);
            } else {
                part.insert(key.to_string(), value.clone());
            }
        });
        if !away {
            drop_old();
        }
    }

    /// A hold written as text: "" takes it away
    pub fn set_text(state: &Path, kind: Kind, key: &str, text: &str) {
        Self::set(
            state,
            kind,
            key,
            &if text.is_empty() {
                Value::Null
            } else {
                json!(text)
            },
        );
    }

    /// A runner's wait by a rule, with its words ("" ends it)
    pub fn set_wait(state: &Path, key: &str, why: &str) {
        Self::set_text(state, Kind::Waiting, key, why);
    }
}

/// How a lane is held: running, paused, stopped or waiting; by you or by a rule; and why
#[derive(Debug, PartialEq)]
pub struct Held {
    pub held: &'static str,
    pub by_you: bool,
    pub why: String,
}

impl Held {
    /// The words for a status line: "paused by you", "stopped: a restart on new code", "waiting: <why>"
    pub fn words(&self) -> String {
        match (self.held, self.by_you) {
            ("running", _) => "running".into(),
            (held, true) => format!("{held} by you"),
            (held, false) => format!("{held}: {}", self.why),
        }
    }
}
