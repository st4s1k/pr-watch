use prw_jira::LookBack;
use prw_store::store::Rx;
use prw_types::failure::Failure;
use prw_types::TicketKey;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::draftunread::DraftUnread;

const NEVER_IN_THE_POST: [&str; 3] = ["links", "answers", "looks-like"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LostPress {
    at: Option<i64>,
    fields: Value,
    body: String,
}

impl LostPress {
    pub fn of(draft: &Value, at: Option<i64>) -> Self {
        let mut fields = draft["fields"].clone();
        if let Some(all) = fields.as_object_mut() {
            for name in NEVER_IN_THE_POST {
                all.remove(name);
            }
            all.retain(|_, value| *value != "" && *value != json!([]));
        }
        Self {
            at,
            fields,
            body: draft["body"].as_str().unwrap_or("").to_string(),
        }
    }

    pub(crate) fn of_all_drafts(rx: &Rx<'_>) -> Result<Vec<Self>, Failure> {
        let drafts: Vec<String> = rx.query_map("SELECT data FROM drafts", [], |row| row.get(0))?;
        let mut lost = Vec::new();
        for data in drafts {
            let draft: Value = serde_json::from_str(&data).map_err(DraftUnread::NotJson)?;
            if draft["mode"] == "create" {
                lost.extend(Self::all(&draft)?);
                lost.extend(Self::cut_off(&draft)?);
            }
        }
        Ok(lost)
    }

    pub fn all(draft: &Value) -> Result<Vec<Self>, DraftUnread> {
        let unanswered = &draft["unanswered"];
        if unanswered.is_null() {
            Ok(Vec::new())
        } else if let Some(kept) = unanswered.as_array() {
            kept.iter().map(Self::read).collect()
        } else {
            Ok(vec![Self::of(draft, unanswered.as_i64())])
        }
    }

    fn cut_off(draft: &Value) -> Result<Option<Self>, DraftUnread> {
        let pressing = &draft["pressing"];
        if pressing.is_null() {
            Ok(None)
        } else if pressing["fields"].is_null() {
            Ok(Some(Self::of(draft, pressing["at"].as_i64())))
        } else {
            Self::read(pressing).map(Some)
        }
    }

    fn read(kept: &Value) -> Result<Self, DraftUnread> {
        Self::deserialize(kept).map_err(DraftUnread::LostPress)
    }

    pub fn keep_cut_off(draft: &mut Value) -> Result<(), DraftUnread> {
        if let Some(cut_off) = Self::cut_off(draft)? {
            let mut all = Self::all(draft)?;
            if !all.iter().any(|one| one.sent_the_same(&cut_off)) {
                all.push(cut_off);
            }
            draft["unanswered"] = json!(all);
            draft["pressing"] = Value::Null;
        }
        Ok(())
    }

    pub(crate) fn may_have_made(&self, key: &str, title: &str) -> bool {
        self.text("summary") == title
            && key
                .parse::<TicketKey>()
                .is_ok_and(|key| key.project() == self.text("project"))
    }

    pub fn sent_the_same(&self, other: &Self) -> bool {
        self.fields == other.fields && self.body == other.body
    }

    pub fn fields(&self) -> &Value {
        &self.fields
    }

    pub fn text(&self, name: &str) -> &str {
        self.fields[name].as_str().unwrap_or("")
    }

    pub fn look_back(&self, now: i64) -> LookBack {
        self.at
            .map_or(LookBack::JustNow, |pressed| LookBack::ToPress {
                pressed,
                now,
            })
    }
}
