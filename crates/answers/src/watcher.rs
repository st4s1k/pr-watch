use prw_types::clock;
use serde_json::{json, Value};

use crate::panel::PanelTone;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WatcherPaused {
    pub since: i64,
    pub text: String,
    pub waiting_for: Vec<String>,
    pub next: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WatcherLast {
    pub at: i64,
    pub said: String,
    pub ok: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WatcherAfterHours {
    pub every: i64,
    pub next: Option<i64>,
    pub from: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WatcherState {
    pub off_since: Option<i64>,
    pub paused: Option<WatcherPaused>,
    pub last: Option<WatcherLast>,
    pub checks: u64,
    pub last_finished: Option<i64>,
    pub last_end: Option<i64>,
    pub interval: i64,
    pub manual: bool,
    pub checking: bool,
    pub after_hours: Option<WatcherAfterHours>,
    pub steps: Value,
    pub notify: bool,
}

impl WatcherState {
    pub fn json(&self) -> Value {
        json!({
            "power": if self.off_since.is_some() { "shut down" } else { "on" },
            "paused": self.paused.as_ref().map(|paused| json!({
                "since": clock::stamp(paused.since),
                "text": paused.text,
                "waitingFor": paused.waiting_for,
                "next": paused.next.map(clock::stamp),
            })),
            "last": self.last.as_ref().map(|last| json!({
                "at": clock::stamp(last.at),
                "said": last.said,
                "ok": last.ok,
            })),
            "checks": self.checks,
            "running": self.off_since.is_none(),
            "elsewhere": false,
            "lastFinished": self.last_finished.map(clock::stamp),
            "lastEnd": self.last_end.map(clock::stamp),
            "interval": self.interval,
            "manual": self.manual,
            "checking": self.checking,
            "afterHours": self.after_hours.as_ref().map(|after| json!({
                "every": after.every,
                "next": after.next.map(clock::stamp),
                "from": after.from,
            })),
            "steps": self.steps,
            "off": self.off_since.map(|since| json!({"since": clock::stamp(since)})),
            "pauseNote": Value::Null,
            "notify": self.notify,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HealthKind {
    #[default]
    Unset,
    Ok,
    Off,
    Down,
    Plain,
}

impl HealthKind {
    pub fn as_str(self) -> &'static str {
        match self {
            HealthKind::Unset => "",
            HealthKind::Ok => "ok",
            HealthKind::Off => "off",
            HealthKind::Down => "down",
            HealthKind::Plain => "plain",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatcherHealth {
    pub level: PanelTone,
    pub kind: HealthKind,
    pub text: String,
    pub since: Option<i64>,
    pub detail: String,
}

impl Default for WatcherHealth {
    fn default() -> Self {
        Self {
            level: PanelTone::Grey,
            kind: HealthKind::Unset,
            text: String::new(),
            since: None,
            detail: String::new(),
        }
    }
}

impl WatcherHealth {
    pub fn json(&self) -> Value {
        let mut map = serde_json::Map::new();
        map.insert("level".into(), json!(self.level));
        map.insert("kind".into(), json!(self.kind.as_str()));
        map.insert("text".into(), json!(self.text));
        if let Some(since) = self.since {
            map.insert("since".into(), json!(clock::stamp(since)));
        }
        map.insert("detail".into(), json!(self.detail));
        Value::Object(map)
    }
}
