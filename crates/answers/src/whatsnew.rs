use serde::{Deserialize, Serialize};

use crate::wire::NullDefault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WhatsNewAsk {
    Since(String),
    At(String),
    Before(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotePart {
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub version: Option<String>,
    pub date: Option<String>,
    pub sha: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub lines: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub parts: Vec<NotePart>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WhatsNew {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub entries: Vec<Note>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub more: bool,
    #[serde(
        default,
        skip_serializing_if = "String::is_empty",
        deserialize_with = "NullDefault::read"
    )]
    pub message: String,
}

impl WhatsNew {
    pub fn parse(body: &str) -> Result<WhatsNew, serde_json::Error> {
        serde_json::from_str(body)
    }
}
