// The New ticket chat's draft, as `GET /api/newticket/draft` gives it, and what `prw` answers a press on it. `prw` works out
// the fields, the lines under the heading, what Jira still needs and, for an edit, the diff of the body against the description
// now in Jira (`DraftBody` draws that). Nothing is written to Jira before a press of Create it.
use crate::chattext::{Block, ChatText};
use crate::draftbody::DraftBody;
use crate::draftwords::DraftWords;
use crate::myprs::null_default;
use crate::prw::Told;
use serde::Deserialize;

/// The newest change the session made to the draft, as the "Updated" note under the heading says it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Change {
    pub n: i64,
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    pub undo: Option<serde_json::Value>,
    #[serde(deserialize_with = "null_default")]
    pub undone: bool,
}

impl Change {
    pub fn can_undo(&self) -> bool {
        !self.undone && self.undo.as_ref().is_some_and(|token| !token.is_null())
    }

    /// What it changed, without the "Changed: " the chat's line starts with.
    pub fn what(&self) -> &str {
        self.text.strip_prefix("Changed: ").unwrap_or(&self.text)
    }

    pub fn clock(&self) -> String {
        prw_core::clock::parse(&self.at).map_or_else(String::new, prw_core::clock::local_time)
    }
}

/// What an edit's ticket was in Jira before the draft.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Before {
    #[serde(deserialize_with = "null_default")]
    pub summary: String,
    #[serde(deserialize_with = "null_default")]
    pub body: String,
}

/// The draft as `prw` reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Draft {
    /// `create`, or `edit` for a ticket already in Jira.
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
    pub like: String,
    #[serde(deserialize_with = "null_default")]
    pub copied: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub empty: Vec<String>,
    /// The links the draft makes, "relates to SHOP-4664".
    #[serde(deserialize_with = "null_default")]
    pub links: Vec<String>,
    /// What Jira still needs.
    #[serde(deserialize_with = "null_default")]
    pub missing: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub lines: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub before: Before,
    pub change: Option<Change>,
    /// The session has shown the draft in the thread: the row shows.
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
    pub fn parse(body: &serde_json::Value) -> Result<Draft, serde_json::Error> {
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

    /// "Create in Jira" or "Update in Jira": what the row and the view are headed.
    pub fn heading(&self) -> &'static str {
        if self.is_edit() {
            "Update in Jira"
        } else {
            "Create in Jira"
        }
    }

    /// "Task under SHOP-4100", or "Changing SHOP-4987" for an edit.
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

    /// The word of the one button that writes to Jira: "Create it", or "Update SHOP-4987".
    pub fn press_word(&self) -> String {
        if self.is_edit() {
            format!("Update {}", self.key)
        } else {
            "Create it".into()
        }
    }

    /// The key at the end of a link, "relates to SHOP-4664" -> "SHOP-4664".
    pub fn link_key(link: &str) -> &str {
        link.rsplit(' ').next().unwrap_or(link)
    }
}

/// What `prw` answered to a press on the draft: it did it (with the ticket's words and address), or why not; a possible
/// duplicate asks "Create anyway"; a draft that changed meanwhile says so.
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

    pub fn refused(message: &str) -> Said {
        Said {
            message: message.to_string(),
            ..Said::default()
        }
    }
}
