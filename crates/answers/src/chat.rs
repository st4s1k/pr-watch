use std::collections::BTreeMap;

use prw_types::model::Model;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::mineparts::Watch;
use crate::wire::NullDefault;

pub type Offer = Model;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatRecord {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub spec: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub hold: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub borrowed: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub buttons: BTreeMap<String, Vec<String>>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl ChatRecord {
    pub fn is_ended(&self) -> bool {
        self.state == "ended"
    }

    pub fn off(&self) -> &'static str {
        if self.hold == "moving" {
            "Its session starts in the new repo"
        } else {
            ""
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub link: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Attached {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommandTrace {
    #[serde(deserialize_with = "NullDefault::read")]
    pub command: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub failed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileTrace {
    #[serde(deserialize_with = "NullDefault::read")]
    pub path: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub edited: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Activity {
    #[serde(deserialize_with = "NullDefault::read")]
    pub started_at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub duration_secs: i64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub thinking: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub commands: Vec<CommandTrace>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub files: Vec<FileTrace>,
}

impl Activity {
    pub fn compact_duration(secs: i64) -> String {
        let secs = secs.max(0);
        let (minutes, hours) = (secs / 60, secs / 3600);
        if hours > 0 {
            format!("{hours}h {:02}m", minutes % 60)
        } else if minutes > 0 {
            format!("{minutes}m {:02}s", secs % 60)
        } else {
            format!("{secs}s")
        }
    }

    pub fn live_secs(&self, now: i64) -> i64 {
        prw_types::clock::parse(&self.started_at)
            .map_or(self.duration_secs, |began| {
                (now - began).max(self.duration_secs)
            })
            .max(0)
    }

    pub fn failed_commands(&self) -> usize {
        self.commands.iter().filter(|cmd| cmd.failed).count()
    }

    pub fn summary(&self, secs: i64) -> String {
        let mut parts = Vec::new();
        if secs > 0 {
            parts.push(format!("Thought {}", Self::compact_duration(secs)));
        }
        if !self.commands.is_empty() {
            let n = self.commands.len();
            let word = if n == 1 { "command" } else { "commands" };
            parts.push(format!("{n} {word}"));
        }
        if !self.files.is_empty() {
            let n = self.files.len();
            let word = if n == 1 { "file" } else { "files" };
            parts.push(format!("{n} {word}"));
        }
        if parts.is_empty() && !self.thinking.is_empty() {
            return "Thought".into();
        }
        parts.join(" \u{b7} ")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatLinks {
    #[serde(deserialize_with = "NullDefault::read")]
    pub jira: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repos: BTreeMap<String, String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub projects: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoundItem {
    pub n: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub recommended: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub why: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub said: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub accepted: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoundCard {
    #[serde(deserialize_with = "NullDefault::read")]
    pub items: Vec<RoundItem>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub open: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
}

impl RoundCard {
    pub fn drawn(&self) -> bool {
        self.items.iter().any(|item| !item.recommended.is_empty())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatModel {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub effort: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub face: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub models: Vec<Offer>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub restart: bool,
}

impl ChatModel {
    pub fn picked(&self) -> Option<&Offer> {
        self.models.iter().find(|one| one.id == self.id)
    }

    pub fn efforts(&self) -> Vec<&str> {
        if let Some(offer) = self.picked() {
            return offer.efforts.iter().map(String::as_str).collect();
        }
        let mut all: Vec<&str> = Vec::new();
        for effort in self.models.iter().flat_map(|one| &one.efforts) {
            if all.iter().all(|seen| *seen != effort.as_str()) {
                all.push(effort);
            }
        }
        all
    }

    pub fn take(&mut self, id: &str, effort: &str) {
        self.id = id.to_string();
        self.effort = effort.to_string();
        let name = self.picked().map_or("Default", |offer| offer.name.as_str());
        let effort = if effort.is_empty() { "default" } else { effort };
        self.face = format!("{name} \u{b7} {effort}");
    }

    pub fn with_model(&self, offer: &Offer) -> (String, String) {
        let effort = if offer.efforts.contains(&self.effort) {
            self.effort.clone()
        } else {
            offer.efforts.first().cloned().unwrap_or_default()
        };
        (offer.id.clone(), effort)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fields {
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub label: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub title: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub sources: Vec<Source>,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub attachments: Vec<Attached>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undo: Option<Value>,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "NullDefault::is_false"
    )]
    pub undone: bool,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub action: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub key: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub id: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub build: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "NullDefault::is_zero"
    )]
    pub version: i64,
    #[serde(
        rename = "surfaceId",
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub surface_id: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub messages: Vec<Value>,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub acted: Vec<String>,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "NullDefault::is_false"
    )]
    pub closed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<RoundCard>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activity: Option<Activity>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatMessage {
    pub n: i64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub who: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub fields: Fields,
    #[serde(deserialize_with = "NullDefault::read")]
    pub run: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub settled: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub buttons: Vec<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl ChatMessage {
    pub fn can_undo(&self) -> bool {
        self.fields
            .undo
            .as_ref()
            .is_some_and(|token| !token.is_null())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    #[serde(deserialize_with = "NullDefault::read")]
    pub waits: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub unread: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ThreadAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    pub chat: ChatRecord,
    #[serde(deserialize_with = "NullDefault::read")]
    pub messages: Vec<ChatMessage>,
    pub live: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub busy: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub now: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub now_since: String,
    pub activity: Option<Activity>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub no_answer: bool,
    pub seen: Option<i64>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub working: String,
    pub terminal: Option<Watch>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub links: ChatLinks,
    #[serde(flatten)]
    pub marks: Marks,
    #[serde(deserialize_with = "NullDefault::read")]
    pub session: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub model: ChatModel,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl ThreadAnswer {
    pub fn parse(body: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn parse_value(body: &Value) -> Result<Self, serde_json::Error> {
        serde_json::from_value(body.clone())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketChat {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub on: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub line: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub waits: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub unread: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub last: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketChatsAnswer {
    #[serde(
        default = "NullDefault::default_true",
        deserialize_with = "NullDefault::read_true"
    )]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub chats: BTreeMap<String, TicketChat>,
}

impl TicketChatsAnswer {
    pub fn parse(body: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatTextAttach {
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatFileAttach {
    pub name: String,
    pub b64: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatSend {
    pub text: String,
    pub texts: Vec<ChatTextAttach>,
    pub files: Vec<ChatFileAttach>,
    pub start: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetAction {
    pub n: i64,
    pub label: String,
    pub key: String,
    pub name: String,
    pub source_component_id: String,
    pub context: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatPress {
    Open {
        args: Value,
    },
    Send {
        id: String,
        send: ChatSend,
    },
    Stop {
        id: String,
    },
    Model {
        id: String,
        model: String,
        effort: String,
    },
    Close {
        id: String,
    },
    Clear {
        id: String,
    },
    Undo {
        id: String,
        n: i64,
    },
    Seen {
        id: String,
        n: i64,
    },
    Widget {
        id: String,
        action: WidgetAction,
    },
    WidgetClose {
        id: String,
        n: i64,
    },
}

impl ChatPress {
    pub fn chat_id(&self) -> Option<&str> {
        match self {
            Self::Open { .. } => None,
            Self::Send { id, .. }
            | Self::Stop { id }
            | Self::Model { id, .. }
            | Self::Close { id }
            | Self::Clear { id }
            | Self::Undo { id, .. }
            | Self::Seen { id, .. }
            | Self::Widget { id, .. }
            | Self::WidgetClose { id, .. } => Some(id.as_str()),
        }
    }

    pub fn to_api_body(&self) -> Value {
        match self {
            Self::Open { args } => json!({"args": args}),
            Self::Send { id, send } => {
                if send.start
                    && send.text.is_empty()
                    && send.texts.is_empty()
                    && send.files.is_empty()
                {
                    return json!({"id": id, "start": true});
                }
                let mut body = json!({
                    "id": id,
                    "text": send.text,
                    "texts": send.texts,
                    "files": send.files,
                });
                if send.start {
                    body["start"] = json!(true);
                }
                body
            }
            Self::Stop { id } | Self::Close { id } | Self::Clear { id } => json!({"id": id}),
            Self::Model { id, model, effort } => {
                json!({"id": id, "model": model, "effort": effort})
            }
            Self::Undo { id, n } | Self::Seen { id, n } | Self::WidgetClose { id, n } => {
                json!({"id": id, "n": n})
            }
            Self::Widget { id, action } => {
                let mut body = json!({
                    "id": id,
                    "n": action.n,
                    "label": action.label,
                    "action": {
                        "name": action.name,
                        "sourceComponentId": action.source_component_id,
                        "context": action.context,
                    },
                });
                if !action.key.is_empty() {
                    body["key"] = json!(action.key);
                }
                body
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatPressOutcome {
    pub chat_id: Option<String>,
    pub stored_n: Option<i64>,
    pub seen: Option<i64>,
    pub message: String,
    pub raw: Value,
}

impl ChatPressOutcome {
    pub fn from_reply(value: Value) -> Self {
        Self {
            chat_id: value["chat"]["id"].as_str().map(str::to_string),
            stored_n: value["messages"][0]["n"].as_i64(),
            seen: value["seen"].as_i64(),
            message: value["message"].as_str().unwrap_or_default().to_string(),
            raw: value,
        }
    }
}
