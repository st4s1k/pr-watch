use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::whatsnew::Note;
use crate::wire::NullDefault;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Show {
    Line,
    Button,
    #[default]
    #[serde(other)]
    None,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateText {
    #[serde(deserialize_with = "NullDefault::read")]
    pub sub: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub warnings: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateLine {
    #[serde(deserialize_with = "NullDefault::read")]
    pub show: Show,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    pub why: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub dialog: UpdateText,
}

impl UpdateLine {
    pub fn said(&self) -> String {
        match &self.why {
            Some(why) => format!("{} \u{b7} {why}", self.words),
            None => self.words.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateApplyAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed_app: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub restarting: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub updated: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl UpdateApplyAnswer {
    pub fn link(&self) -> Option<String> {
        self.extra
            .get("link")
            .and_then(Value::as_str)
            .filter(|url| !url.is_empty())
            .map(str::to_string)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateInstall {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
}

impl UpdateInstall {
    pub fn ok(message: impl Into<String>) -> Self {
        Self {
            ok: true,
            message: message.into(),
            link: None,
        }
    }

    pub fn failed(message: impl Into<String>, link: Option<String>) -> Self {
        Self {
            ok: false,
            message: message.into(),
            link: link.filter(|url| !url.is_empty()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateCheckAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub message: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}
