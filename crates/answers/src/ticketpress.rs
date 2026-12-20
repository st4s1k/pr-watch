use std::collections::BTreeMap;

use prw_types::StateVersion;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::tickets::{OwnerLine, TicketCard, Tickets};
use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketGroupEntry {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub story: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    pub now: Option<OwnerLine>,
    pub card: Option<TicketCard>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub running: bool,
    pub version: StateVersion,
    #[serde(deserialize_with = "NullDefault::read")]
    pub listed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketGroupsAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub login: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tickets: BTreeMap<String, TicketGroupEntry>,
}

impl TicketGroupsAnswer {
    pub fn parse(body: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Comment {
    pub key: String,
    pub id: String,
    pub who: String,
    pub full: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub body: Value,
    #[serde(skip)]
    pub markdown: String,
}

impl Comment {
    pub fn when(&self) -> String {
        self.full
            .get(..16)
            .map_or_else(|| self.full.clone(), |day| day.replace('T', " "))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Comments {
    pub ok: Option<bool>,
    pub message: String,
    pub rows: Vec<Comment>,
}

impl Comments {
    pub fn parse(body: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn failure(&self) -> Option<&str> {
        (self.ok == Some(false)).then_some(self.message.as_str())
    }

    pub fn threads_of(&self, key: &str) -> Vec<(&Comment, Vec<&Comment>)> {
        let own: Vec<&Comment> = self.rows.iter().filter(|row| row.key == key).collect();
        let first = |one: &Comment| {
            one.parent.as_ref().is_none_or(|parent| {
                !own.iter()
                    .any(|row| &row.id == parent && row.parent.is_none())
            })
        };
        own.iter()
            .filter(|one| first(one))
            .map(|one| {
                let replies = own
                    .iter()
                    .filter(|reply| reply.parent.as_deref() == Some(one.id.as_str()))
                    .copied()
                    .collect();
                (*one, replies)
            })
            .collect()
    }

    pub fn count_of(&self, key: &str) -> usize {
        self.rows.iter().filter(|row| row.key == key).count()
    }

    pub fn to_read_json(&self) -> Value {
        if self.ok == Some(false) {
            return json!({"ok": false, "message": self.message});
        }
        let rows: Vec<Value> = self
            .rows
            .iter()
            .map(|one| {
                let mut row = json!({
                    "key": one.key,
                    "id": one.id,
                    "who": one.who,
                    "full": one.full,
                    "ago": "",
                    "body": one.body,
                    "url": one.url,
                });
                if let Some(parent) = &one.parent {
                    row["parent"] = json!(parent);
                }
                row
            })
            .collect();
        json!({"ok": self.ok.unwrap_or(true), "rows": rows})
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StatusMoveRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub status: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub how: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StatusesAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub names: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub projects: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub failed: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub line: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub error: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: BTreeMap<String, StatusMoveRow>,
}

impl StatusesAnswer {
    pub fn parse(body: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClaimQuestion {
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sub: String,
}

impl ClaimQuestion {
    pub fn parse(body: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TicketPress {
    Stop,
    Start {
        full: Option<bool>,
    },
    Unclaim,
    Mine,
    JiraMove {
        point: String,
        yes: bool,
    },
    Auto {
        on: bool,
    },
    Build,
    Answer {
        text: String,
    },
    Choose {
        id: String,
        question: usize,
        choice: usize,
    },
    Steps {
        does: String,
        step: String,
    },
    QuestionDismiss {
        id: String,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TicketPressOutcome {
    pub message: String,
    pub answer: Tickets,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TicketPressRefusal {
    pub refusal: crate::refusal::Refusal,
    pub answer: Box<Tickets>,
}
