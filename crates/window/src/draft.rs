use crate::chattext::{Block, ChatText};
use crate::draftbody::DraftBody;
use crate::draftwords::DraftWords;
use crate::myprs::null_default;
use crate::prw::Told;
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Change {
    pub n: i64,
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    pub undo: Option<Value>,
    #[serde(deserialize_with = "null_default")]
    pub undone: bool,
}

impl Change {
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Before {
    #[serde(deserialize_with = "null_default")]
    pub summary: String,
    #[serde(deserialize_with = "null_default")]
    pub body: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Draft {
    #[serde(deserialize_with = "null_default")]
    pub mode: String,
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub version: i64,
    #[serde(deserialize_with = "null_default", rename = "type")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub summary: String,
    #[serde(deserialize_with = "null_default")]
    pub parent: String,
    #[serde(deserialize_with = "null_default")]
    pub answers: String,
    #[serde(deserialize_with = "null_default")]
    pub like: String,
    #[serde(deserialize_with = "null_default")]
    pub copied: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub empty: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub links: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub missing: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub lines: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub before: Before,
    pub change: Option<Change>,
    #[serde(deserialize_with = "null_default")]
    pub ready: bool,
    #[serde(flatten)]
    pub body: DraftBody,
    #[serde(skip)]
    pub words: DraftWords,
    #[serde(skip)]
    pub blocks: Vec<Block>,
}

impl Draft {
    pub fn parse(body: &Value) -> Result<Draft, serde_json::Error> {
        let mut draft = Draft::deserialize(body)?;
        draft.words = DraftWords::of(&draft);
        if draft.body.diff.is_none() {
            draft.blocks = ChatText::blocks(&draft.body.body);
        }
        Ok(draft)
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub ok: bool,
    pub message: String,
    pub link: String,
    pub duplicate: String,
    pub changed: bool,
}

impl Said {
    pub fn of(told: &Told) -> Said {
        let text = |key: &str| told.body[key].as_str().unwrap_or_default().to_string();
        Said {
            ok: told.ok,
            message: text("message"),
            link: text("link"),
            duplicate: text("duplicate"),
            changed: told.body["changed"] == true,
        }
    }

    pub fn written(written: &Value) -> Said {
        let text = |key: &str| written[key].as_str().unwrap_or_default().to_string();
        Said {
            ok: true,
            message: text("message"),
            link: text("link"),
            ..Said::default()
        }
    }

    pub fn refused(message: &str) -> Said {
        Said {
            message: message.to_string(),
            ..Said::default()
        }
    }
}
