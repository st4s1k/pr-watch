use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HoldNote {
    pub reason: String,
    pub since: String,
    pub until: Option<String>,
    pub limit: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BlockedByNote {
    pub session: String,
    pub state: String,
    pub at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UsageWaitNote {
    pub limit: Option<String>,
    pub until: Option<String>,
    pub prompt: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ShortFlags {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub conflict: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub checks: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QueuedFlags {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub waits_for_worker: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub placed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QueuedWaitFlags {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub retried: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pushes: Option<bool>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QueuedNote {
    pub why: String,
    pub at: String,
    pub held: Option<HoldNote>,
    pub holds: Vec<HoldNote>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<i64>,
    #[serde(flatten)]
    pub flags: QueuedFlags,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked_by: Option<BlockedByNote>,
    #[serde(flatten)]
    pub wait: QueuedWaitFlags,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting_since: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quiet_until: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unanswered: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan_until: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage_wait: Option<UsageWaitNote>,
    #[serde(flatten)]
    pub short: ShortFlags,
}

impl QueuedNote {
    pub fn json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BackgroundFlags {
    pub by_hand: bool,
    pub goes_on_next: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub resume: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BackgroundActivity {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ending: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub asking: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BackgroundNote {
    pub phase: String,
    pub name: Option<String>,
    pub session: Option<String>,
    pub started_at: String,
    pub since: String,
    #[serde(flatten)]
    pub flags: BackgroundFlags,
    pub held: Option<HoldNote>,
    pub holds: Vec<HoldNote>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attach: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cli: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cli_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cli_why: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub continued_from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(flatten)]
    pub short: ShortFlags,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queued_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub begun_at: Option<String>,
    #[serde(flatten)]
    pub activity: BackgroundActivity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paused: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<String>,
}

impl BackgroundNote {
    pub fn reviewing(&self) -> bool {
        self.phase == "reviewing"
    }

    pub fn json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReviewCardNote {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queued: Option<QueuedNote>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<BackgroundNote>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_started: Option<String>,
}

impl ReviewCardNote {
    pub fn reviewing(&self) -> bool {
        self.background
            .as_ref()
            .is_some_and(BackgroundNote::reviewing)
    }

    pub fn queued_json(&self) -> Value {
        self.queued.as_ref().map_or(Value::Null, QueuedNote::json)
    }

    pub fn background_json(&self) -> Value {
        self.background
            .as_ref()
            .map_or(Value::Null, BackgroundNote::json)
    }

    pub fn not_started_json(&self) -> Value {
        self.not_started
            .as_ref()
            .map_or(Value::Null, |why| json!(why))
    }

    pub fn json(&self) -> Value {
        let mut map = Map::new();
        if let Some(queued) = &self.queued {
            map.insert("queued".into(), queued.json());
        }
        if let Some(background) = &self.background {
            map.insert("background".into(), background.json());
        }
        if let Some(not_started) = &self.not_started {
            map.insert("notStarted".into(), json!(not_started));
        }
        Value::Object(map)
    }
}
