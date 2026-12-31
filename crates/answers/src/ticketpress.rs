use std::cmp::Reverse;
use std::collections::BTreeMap;

use chrono::{DateTime, FixedOffset};
use prw_types::loads::{Load, Loads};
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

    fn instant(&self) -> Option<DateTime<FixedOffset>> {
        DateTime::parse_from_rfc3339(&self.full)
            .or_else(|_| DateTime::parse_from_str(&self.full, "%Y-%m-%dT%H:%M:%S%.f%z"))
            .ok()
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
    pub fn failure(&self) -> Option<&str> {
        (self.ok == Some(false)).then_some(self.message.as_str())
    }

    pub fn threads_of(&self, key: &str) -> Vec<(&Comment, Vec<&Comment>)> {
        Loads::note(Load::CommentThreads);
        let own: Vec<&Comment> = self.rows.iter().filter(|row| row.key == key).collect();
        let first = |one: &Comment| {
            one.parent.as_ref().is_none_or(|parent| {
                !own.iter()
                    .any(|row| &row.id == parent && row.parent.is_none())
            })
        };
        let mut threads: Vec<_> = own
            .iter()
            .filter(|one| first(one))
            .map(|one| {
                let mut replies: Vec<&Comment> = own
                    .iter()
                    .filter(|reply| reply.parent.as_deref() == Some(one.id.as_str()))
                    .copied()
                    .collect();
                replies.sort_by_cached_key(|reply| {
                    let at = reply.instant();
                    (at.is_none(), at)
                });
                let newest = std::iter::once(*one)
                    .chain(replies.iter().copied())
                    .filter_map(Comment::instant)
                    .max();
                (newest, *one, replies)
            })
            .collect();
        threads.sort_by_key(|(newest, _, _)| Reverse(*newest));
        threads
            .into_iter()
            .map(|(_, one, replies)| (one, replies))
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClaimQuestion {
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sub: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TicketPress {
    Stop,
    Start {
        full: Option<bool>,
    },
    Unclaim,
    Mine,
    Unblock,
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
    Mark {
        marks: Vec<serde_json::Value>,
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

#[cfg(test)]
#[path = "tests/ticketpress.rs"]
mod tests;
