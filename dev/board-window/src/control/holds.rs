use crate::cmds::files::update_record;
use crate::reader::doctors::LANES;
use crate::watchdog::pressure::PROC_WHY;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub const ALL: &str = "all";
pub const WATCHDOG_KEY: &str = "watchdog";
const WATCHDOG_TMUX: &str = "pr-watch-watchdog";
pub(crate) use crate::reader::holds::OFF_WHY;
const RUNNERS: usize = 5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Paused,
    Stopped,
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

#[derive(Clone, Default, Debug)]
pub struct Holds {
    pub paused: BTreeMap<String, Pause>,
    pub stopped: BTreeMap<String, Stop>,
    pub waiting: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pause {
    pub at: String,
    pub why: String,
}

impl Pause {
    pub fn value(&self) -> Value {
        json!({"at": self.at, "why": self.why})
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub at: String,
    pub why: String,
    pub by_you: bool,
}

impl Stop {
    pub fn value(&self) -> Value {
        if self.by_you {
            json!({"at": self.at, "why": self.why, "by": "you"})
        } else {
            json!({"at": self.at, "why": self.why})
        }
    }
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

    fn pauses(value: Option<&Value>) -> BTreeMap<String, Pause> {
        let Some(Value::Object(map)) = value else {
            return BTreeMap::new();
        };
        map.iter()
            .filter_map(|(k, v)| {
                let pause = if let Some(at) = v.as_str() {
                    Pause {
                        at: at.to_string(),
                        why: String::new(),
                    }
                } else {
                    let at = v.get("at").and_then(Value::as_str)?;
                    let why = v.get("why").and_then(Value::as_str).unwrap_or("");
                    Pause {
                        at: at.to_string(),
                        why: why.to_string(),
                    }
                };
                Some((k.clone(), pause))
            })
            .collect()
    }

    pub fn parse(text: &str) -> Holds {
        let json: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let stopped = match json.get("stopped") {
            Some(Value::Object(map)) => map
                .iter()
                .map(|(k, v)| {
                    let text =
                        |key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_string();
                    let why = text("why");
                    let by_you = match v.get("by").and_then(Value::as_str) {
                        Some(by) => by == "you",
                        None => why != super::restart::RESTART_WHY,
                    };
                    (
                        k.clone(),
                        Stop {
                            at: text("at"),
                            why,
                            by_you,
                        },
                    )
                })
                .collect(),
            _ => BTreeMap::new(),
        };
        Holds {
            paused: Self::pauses(json.get("paused")),
            stopped,
            waiting: Self::texts(json.get("waiting")),
        }
    }

    pub fn read(state: &Path) -> Holds {
        Self::parse(&std::fs::read_to_string(state.join("holds.json")).unwrap_or_default())
    }

    pub fn paused_by_scan(state: &Path, key: &str) -> bool {
        let text = std::fs::read_to_string(state.join("holds.json")).unwrap_or_default();
        let json: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        json.get("paused")
            .and_then(|p| p.get(key))
            .and_then(|v| v.get("by"))
            .and_then(Value::as_str)
            == Some("scan")
    }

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
            return held("stopped", stop.by_you, &stop.why);
        }
        let pause = self
            .paused
            .get(lane)
            .or_else(|| is_runner.then(|| self.paused.get(ALL)).flatten());
        if let Some(pause) = pause {
            return held("paused", pause.why != PROC_WHY, &pause.why);
        }
        match self.waiting.get(lane) {
            Some(why) => held("waiting", false, why),
            None => held("running", false, ""),
        }
    }

    pub fn set(state: &Path, kind: Kind, key: &str, value: &Value) {
        let old = kind.old_names(key, state.join(".lane-ids").exists());
        let now: Option<Value> = match kind {
            Kind::Paused => Self::read(state).paused.get(key).map(Pause::value),
            Kind::Waiting => Self::read(state).waiting.get(key).map(|v| json!(v)),
            Kind::Stopped => Self::read(state).stopped.get(key).map(Stop::value),
        };
        let away = value.is_null();
        let drop_old = || {
            for name in &old {
                let _ = std::fs::remove_file(state.join(name));
            }
        };
        if away {
            drop_old();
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
            if let Some(part) = part.as_object_mut() {
                if away {
                    part.remove(key);
                } else {
                    part.insert(key.to_string(), value.clone());
                }
            }
        });
        if !away {
            drop_old();
        }
    }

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

    pub fn set_wait(state: &Path, key: &str, why: &str) {
        Self::set_text(state, Kind::Waiting, key, why);
    }
}

#[derive(Debug, PartialEq)]
pub struct Held {
    pub held: &'static str,
    pub by_you: bool,
    pub why: String,
}

impl Held {
    pub fn words(&self) -> String {
        match (self.held, self.by_you) {
            ("running", _) => "running".into(),
            (held, true) if self.why.is_empty() => format!("{held} by you"),
            (held, true) => format!("{held} by you: {}", self.why),
            (held, false) => format!("{held}: {}", self.why),
        }
    }
}
