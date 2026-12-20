use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DraftChange {
    pub n: i64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    pub undo: Option<Value>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub undone: bool,
}

impl DraftChange {
    pub fn can_undo(&self) -> bool {
        !self.undone && self.undo.as_ref().is_some_and(|token| !token.is_null())
    }

    pub fn what(&self) -> &str {
        self.text.strip_prefix("Changed: ").unwrap_or(&self.text)
    }

    pub fn clock(&self) -> String {
        prw_types::clock::parse(&self.at).map_or_else(String::new, prw_types::clock::local_time)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DraftBefore {
    #[serde(deserialize_with = "NullDefault::read")]
    pub summary: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub body: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated: Option<String>,
}

impl DraftBefore {
    pub fn is_empty(&self) -> bool {
        self.summary.is_empty() && self.body.is_empty() && self.updated.is_none()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffPiece {
    pub text: String,
    #[serde(default)]
    pub marked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum DiffRow {
    Context {
        text: String,
    },
    Fold {
        n: usize,
        text: String,
        #[serde(default)]
        lines: Vec<String>,
    },
    Removed {
        parts: Vec<DiffPiece>,
    },
    Added {
        parts: Vec<DiffPiece>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyDiff {
    pub head: String,
    #[serde(default)]
    pub same: bool,
    #[serde(default)]
    pub rows: Vec<DiffRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftBody {
    #[serde(default)]
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<BodyDiff>,
}

impl DraftBody {
    pub fn parse(body: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Draft {
    #[serde(deserialize_with = "NullDefault::read")]
    pub mode: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub version: i64,
    #[serde(deserialize_with = "NullDefault::read", rename = "type")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub summary: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub parent: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub answers: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub like: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub copied: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub empty: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub links: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub missing: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub lines: Vec<String>,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "DraftBefore::is_empty"
    )]
    pub before: DraftBefore,
    pub change: Option<DraftChange>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub ready: bool,
    #[serde(flatten)]
    pub body: DraftBody,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Draft {
    pub fn parse(body: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn parse_value(body: &Value) -> Result<Self, serde_json::Error> {
        serde_json::from_value(body.clone())
    }

    pub fn is_edit(&self) -> bool {
        self.mode == "edit"
    }

    pub fn heading(&self) -> &'static str {
        if self.is_edit() {
            "Update in Jira"
        } else {
            "Create in Jira"
        }
    }

    pub fn where_(&self) -> String {
        if self.is_edit() {
            return format!("Changing {}", self.key);
        }
        let kind = if self.kind.is_empty() {
            "Ticket"
        } else {
            &self.kind
        };
        if self.parent.is_empty() {
            kind.to_string()
        } else {
            format!("{kind} under {}", self.parent)
        }
    }

    pub fn press_word(&self) -> String {
        if self.is_edit() {
            format!("Update {}", self.key)
        } else {
            "Create it".into()
        }
    }

    pub fn link_key(link: &str) -> &str {
        link.rsplit(' ').next().unwrap_or(link)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DraftWritten {
    #[serde(deserialize_with = "NullDefault::read")]
    pub message: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub link: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DraftRead {
    Draft(Box<Draft>),
    Written(DraftWritten),
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DraftPress {
    Create { anyway: bool },
    Update,
    Discard,
    Unlink { key: String },
    Title { summary: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DraftSaid {
    pub ok: bool,
    pub message: String,
    pub link: String,
    pub duplicate: String,
    pub changed: bool,
    pub version: Option<i64>,
}

impl DraftSaid {
    pub fn written(written: DraftWritten) -> Self {
        Self {
            ok: true,
            message: written.message,
            link: written.link,
            ..Self::default()
        }
    }

    pub fn refused(message: &str) -> Self {
        Self {
            message: message.to_string(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DraftReply {
    pub code: u16,
    pub said: DraftSaid,
    pub key: String,
    pub not_linked: Vec<String>,
    pub changed_in_jira: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NeededAsk {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub story: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub what: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub why: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: i64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub say: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub again: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub from: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub line: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl NeededAsk {
    pub fn is_open(&self) -> bool {
        self.state == "open"
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NeededAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub asks: Vec<NeededAsk>,
}

impl NeededAnswer {
    pub fn parse(body: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeededHow {
    Open,
    Chat,
}

impl NeededHow {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Chat => "chat",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskPress {
    Open { id: String, how: NeededHow },
    Dismiss { id: String },
}

impl AskPress {
    pub fn id(&self) -> String {
        match self {
            AskPress::Open { id, .. } | AskPress::Dismiss { id } => format!("needed {id}"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NeededOpened {
    pub chat_id: String,
}
