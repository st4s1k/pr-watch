use crate::cmds::files::{pretty, put_unique, strict_object, with_lock};
use crate::reader::doctors::LANES;
use crate::watchdog::pressure::PROC_WHY;
use crate::Error;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const ALL: &str = "all";
pub const WATCHDOG_KEY: &str = "watchdog";
pub(crate) use crate::reader::holds::OFF_WHY;
const RUNNERS: usize = 5;
const FILE: &str = "state/holds.json";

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
}

#[derive(Clone, Default, Debug)]
pub struct Holds {
    pub paused: BTreeMap<String, Pause>,
    pub stopped: BTreeMap<String, Stop>,
    pub waiting: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bar {
    Paused,
    Unread(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pause {
    pub at: String,
    pub why: String,
    pub by_scan: bool,
}

impl Pause {
    pub fn value(&self) -> Value {
        if self.by_scan {
            json!({"at": self.at, "why": self.why, "by": "scan"})
        } else {
            json!({"at": self.at, "why": self.why})
        }
    }

    pub fn since_and_why(&self) -> String {
        let since = self.at.get(..16).unwrap_or(&self.at).replace('T', " ");
        match self.why.trim() {
            "" => format!("paused since {since}"),
            why => format!("paused since {since}, {why}"),
        }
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
                        by_scan: false,
                    }
                } else {
                    let at = v.get("at").and_then(Value::as_str)?;
                    let why = v.get("why").and_then(Value::as_str).unwrap_or("");
                    let by_scan = v.get("by").and_then(Value::as_str) == Some("scan");
                    Pause {
                        at: at.to_string(),
                        why: why.to_string(),
                        by_scan,
                    }
                };
                Some((k.clone(), pause))
            })
            .collect()
    }

    fn from_map(record: &Map<String, Value>) -> Holds {
        let stopped = match record.get("stopped") {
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
            paused: Self::pauses(record.get("paused")),
            stopped,
            waiting: Self::texts(record.get("waiting")),
        }
    }

    pub fn parse(text: &str) -> Holds {
        let record: Map<String, Value> = serde_json::from_str(text).unwrap_or_default();
        Self::from_map(&record)
    }

    pub fn read(state: &Path) -> Result<Holds, Error> {
        let record = strict_object(&state.join("holds.json"), FILE)
            .map_err(|e| Error::Unread(format!("{e}; fix or delete it")))?;
        Ok(Self::from_map(&record))
    }

    pub fn shown(state: &Path) -> Holds {
        Self::read(state).unwrap_or_default()
    }

    pub fn bar(state: &Path, id: &str) -> Option<Bar> {
        let holds = match Self::read(state) {
            Ok(holds) => holds,
            Err(err) => return Some(Bar::Unread(err.to_string())),
        };
        let own_only = matches!(id, "optimizer" | "finder");
        let paused = (!id.is_empty() && holds.paused.contains_key(id))
            || (!own_only && holds.paused.contains_key(ALL));
        paused.then_some(Bar::Paused)
    }

    pub fn bars(state: &Path, id: &str) -> Option<String> {
        Self::bar(state, id).map(|bar| match bar {
            Bar::Paused => crate::session::waits::PAUSED_WHY.to_string(),
            Bar::Unread(why) => why,
        })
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

    fn update(
        state: &Path,
        change: impl FnOnce(&mut Map<String, Value>) -> bool,
    ) -> Result<(), Error> {
        let path = state.join("holds.json");
        let lock = PathBuf::from(format!("{}.lock.d", path.display()));
        with_lock(&lock, || {
            let mut record = strict_object(&path, FILE)?;
            if !change(&mut record) {
                return Ok(());
            }
            put_unique(&path, &pretty(&Value::Object(record)))
        })
        .map_err(|e| Error::Failed(format!("{FILE}: {e}")))?
    }

    pub fn set_many(state: &Path, kind: Kind, keys: &[&str], value: &Value) -> Result<(), Error> {
        let away = value.is_null();
        Self::update(state, |record| {
            let mut changed = false;
            for key in keys {
                let existing = record
                    .get(kind.name())
                    .and_then(Value::as_object)
                    .and_then(|part| part.get(*key));
                let same = if away {
                    existing.is_none()
                } else {
                    existing == Some(value)
                };
                if same {
                    continue;
                }
                let part = record
                    .entry(kind.name())
                    .or_insert_with(|| Value::Object(Map::new()));
                if !part.is_object() {
                    *part = Value::Object(Map::new());
                }
                if let Some(part) = part.as_object_mut() {
                    if away {
                        part.remove(*key);
                    } else {
                        part.insert((*key).to_string(), value.clone());
                    }
                    changed = true;
                }
            }
            changed
        })
    }

    pub fn set(state: &Path, kind: Kind, key: &str, value: &Value) -> Result<(), Error> {
        Self::set_many(state, kind, &[key], value)
    }

    pub fn set_text(state: &Path, kind: Kind, key: &str, text: &str) -> Result<(), Error> {
        Self::set(
            state,
            kind,
            key,
            &if text.is_empty() {
                Value::Null
            } else {
                json!(text)
            },
        )
    }

    pub fn set_wait(state: &Path, key: &str, why: &str) -> Result<(), Error> {
        Self::set_text(state, Kind::Waiting, key, why)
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
