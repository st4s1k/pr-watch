use std::collections::BTreeMap;

use prw_types::PrNumber;
use serde_json::{json, Map, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThreadOwnerKind {
    #[default]
    Waits,
    Holds,
    Approval,
    Idle,
    OnIt,
    Stuck,
    Sent,
}

impl ThreadOwnerKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            ThreadOwnerKind::Waits => "waits",
            ThreadOwnerKind::Holds => "holds",
            ThreadOwnerKind::Approval => "approval",
            ThreadOwnerKind::Idle => "idle",
            ThreadOwnerKind::OnIt => "on it",
            ThreadOwnerKind::Stuck => "stuck",
            ThreadOwnerKind::Sent => "sent",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadOwner {
    pub kind: ThreadOwnerKind,
    pub who: String,
    pub since: Option<String>,
    pub at: Option<String>,
    pub told: Option<String>,
    pub answered: bool,
    pub nudged: Option<String>,
    pub comment: bool,
    pub acts: Option<ThreadOwnerKind>,
    pub ids: Vec<String>,
}

impl ThreadOwner {
    pub fn json(&self) -> Value {
        let mut map = Map::new();
        map.insert("kind".into(), json!(self.kind.as_str()));
        match self.kind {
            ThreadOwnerKind::Waits => {}
            ThreadOwnerKind::Holds => {
                map.insert("who".into(), json!(self.who));
                map.insert("since".into(), json!(self.since));
                if let Some(told) = &self.told {
                    map.insert("told".into(), json!(told));
                    map.insert("answered".into(), json!(self.answered));
                }
            }
            ThreadOwnerKind::Approval | ThreadOwnerKind::Idle | ThreadOwnerKind::OnIt => {
                map.insert("who".into(), json!(self.who));
                map.insert("since".into(), json!(self.since));
            }
            ThreadOwnerKind::Stuck => {
                map.insert("who".into(), json!(self.who));
                map.insert("since".into(), json!(self.since));
                map.insert("nudged".into(), json!(self.nudged));
            }
            ThreadOwnerKind::Sent => {
                map.insert("who".into(), json!(self.who));
                map.insert("at".into(), json!(self.at));
            }
        }
        if self.comment {
            map.insert("comment".into(), json!(true));
        }
        if let Some(acts) = self.acts {
            map.insert("acts".into(), json!(acts.as_str()));
            map.insert("ids".into(), json!(self.ids));
        }
        Value::Object(map)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TellToldStatus {
    #[default]
    Told,
    Held,
}

impl TellToldStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            TellToldStatus::Told => "told",
            TellToldStatus::Held => "held",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TellTold {
    pub at: String,
    pub status: TellToldStatus,
    pub name: String,
}

impl TellTold {
    pub fn json(&self) -> Value {
        json!({
            "at": self.at,
            "status": self.status.as_str(),
            "name": self.name,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TellKind {
    #[default]
    None,
    Off,
    Stopped,
    Started,
    Telling,
}

impl TellKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            TellKind::None => "none",
            TellKind::Off => "off",
            TellKind::Stopped => "stopped",
            TellKind::Started => "started",
            TellKind::Telling => "telling",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TellState {
    pub state: TellKind,
    pub stopped: bool,
    pub name: Option<String>,
    pub session: Option<String>,
    pub ours: bool,
    pub ticket: Option<String>,
    pub number: PrNumber,
    pub ids: Option<Vec<String>>,
    pub told: Option<TellTold>,
    pub holds: Option<String>,
    pub leftovers: Vec<String>,
}

impl TellState {
    pub fn json(&self) -> Value {
        json!({
            "state": self.state.as_str(),
            "stopped": self.stopped,
            "name": self.name,
            "session": self.session,
            "ours": self.ours,
            "ticket": self.ticket,
            "number": self.number,
            "ids": self.ids,
            "told": self.told.as_ref().map(TellTold::json),
            "holds": self.holds,
            "leftovers": self.leftovers,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThreadAnswerPart {
    Text {
        text: String,
    },
    List {
        start: Option<i64>,
        items: Vec<String>,
    },
    Code {
        text: String,
    },
    Diff {
        line: String,
        text: String,
    },
}

impl ThreadAnswerPart {
    pub fn json(&self) -> Value {
        match self {
            ThreadAnswerPart::Text { text } => json!({"kind": "text", "text": text}),
            ThreadAnswerPart::List { start, items } => {
                json!({"kind": "list", "start": start, "items": items})
            }
            ThreadAnswerPart::Code { text } => json!({"kind": "code", "text": text}),
            ThreadAnswerPart::Diff { line, text } => {
                json!({"kind": "diff", "line": line, "text": text})
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadAnswer {
    pub who: String,
    pub at: Option<String>,
    pub parts: Vec<ThreadAnswerPart>,
}

impl ThreadAnswer {
    pub fn json(&self) -> Value {
        json!({
            "who": self.who,
            "at": self.at,
            "parts": self.parts.iter().map(ThreadAnswerPart::json).collect::<Vec<_>>(),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadWaiting {
    pub since: String,
    pub why: String,
}

impl ThreadWaiting {
    pub fn json(&self) -> Value {
        if self.why.is_empty() {
            json!({"since": self.since})
        } else {
            json!({"since": self.since, "why": self.why})
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardThread {
    pub owners: BTreeMap<String, ThreadOwner>,
    pub tell: Option<TellState>,
    pub threads: BTreeMap<String, Vec<ThreadAnswer>>,
    pub told: BTreeMap<String, String>,
    pub waiting: BTreeMap<String, ThreadWaiting>,
}

impl CardThread {
    pub fn json(&self) -> Value {
        let owners: Map<String, Value> = self
            .owners
            .iter()
            .map(|(k, v)| (k.clone(), v.json()))
            .collect();
        let threads: Map<String, Value> = self
            .threads
            .iter()
            .map(|(k, v)| {
                (
                    k.clone(),
                    Value::Array(v.iter().map(ThreadAnswer::json).collect()),
                )
            })
            .collect();
        let waiting: Map<String, Value> = self
            .waiting
            .iter()
            .map(|(k, v)| (k.clone(), v.json()))
            .collect();
        json!({
            "owners": owners,
            "tell": self.tell.as_ref().map(TellState::json),
            "threads": threads,
            "told": self.told,
            "waiting": waiting,
        })
    }
}
