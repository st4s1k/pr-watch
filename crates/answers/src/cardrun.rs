use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RunStepInfo {
    pub name: String,
    pub what: String,
    pub state: String,
    pub why: Option<String>,
    pub actions: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DidEntry {
    pub step: String,
    pub what: String,
    pub why: String,
    pub count: i64,
    pub kind: String,
}

impl DidEntry {
    pub fn json(&self) -> Value {
        json!([self.step, self.what, self.why, self.count, self.kind])
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        let row = value.as_array()?;
        Some(Self {
            step: row
                .first()
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            what: row
                .get(1)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            why: row
                .get(2)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            count: row.get(3).and_then(Value::as_i64).unwrap_or(1),
            kind: row
                .get(4)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunProgress {
    pub step: usize,
    pub of: usize,
    pub name: String,
    pub detail: String,
    pub waiting: Option<String>,
    pub actions: Option<i64>,
    pub steps: Vec<RunStepInfo>,
    pub did: Vec<DidEntry>,
    pub changed_at: String,
}

impl RunProgress {
    pub fn json(&self) -> Value {
        json!({
            "step": self.step,
            "of": self.of,
            "name": self.name,
            "detail": self.detail,
            "waiting": self.waiting,
            "actions": self.actions,
            "steps": self.steps,
            "did": self.did.iter().map(DidEntry::json).collect::<Vec<_>>(),
            "changedAt": self.changed_at,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunLock {
    pub changed_at: String,
    pub age: i64,
    pub state: String,
    pub local: bool,
    pub step: usize,
    pub of: usize,
    pub name: String,
    pub detail: String,
    pub waiting: Option<String>,
    pub actions: Option<i64>,
    pub steps: Vec<RunStepInfo>,
    pub did: Vec<DidEntry>,
}

impl RunLock {
    pub fn json(&self) -> Value {
        json!({
            "changedAt": self.changed_at,
            "age": self.age,
            "state": self.state,
            "local": self.local,
            "step": self.step,
            "of": self.of,
            "name": self.name,
            "detail": self.detail,
            "waiting": self.waiting,
            "actions": self.actions,
            "steps": self.steps,
            "did": self.did.iter().map(DidEntry::json).collect::<Vec<_>>(),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewedRun {
    pub steps: Vec<RunStepInfo>,
    pub title: String,
    pub did: Vec<DidEntry>,
    pub started_at: String,
    pub ended_at: String,
    pub head: String,
}

impl ReviewedRun {
    pub fn json(&self) -> Value {
        json!({
            "steps": self.steps,
            "title": self.title,
            "did": self.did.iter().map(DidEntry::json).collect::<Vec<_>>(),
            "startedAt": self.started_at,
            "endedAt": self.ended_at,
            "head": self.head,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardRunState {
    pub lock: Option<RunLock>,
    pub progress: Option<RunProgress>,
    pub reviewed: Option<ReviewedRun>,
}
