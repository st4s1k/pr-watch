use prw_jira::LookBack;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::Error;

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

    pub fn all(draft: &Value) -> Result<Vec<Self>, Error> {
        match &draft["unanswered"] {
            Value::Null => Ok(Vec::new()),
            Value::Array(kept) => kept.iter().map(Self::read).collect(),
            contentless => Ok(vec![Self::of(draft, contentless.as_i64())]),
        }
    }

    pub fn cut_off(draft: &Value) -> Result<Option<Self>, Error> {
        let pressing = &draft["pressing"];
        if pressing.is_null() {
            Ok(None)
        } else if pressing["fields"].is_null() {
            Ok(Some(Self::of(draft, pressing["at"].as_i64())))
        } else {
            Self::read(pressing).map(Some)
        }
    }

    fn read(kept: &Value) -> Result<Self, Error> {
        Self::deserialize(kept).map_err(Error::LostPress)
    }

    pub fn note(self, draft: &mut Value) -> Result<(), Error> {
        let mut all = Self::all(draft)?;
        if !all.iter().any(|one| one.sent_the_same(&self)) {
            all.push(self);
        }
        draft["unanswered"] = json!(all);
        Ok(())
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

#[cfg(test)]
#[path = "tests/lostpress.rs"]
mod tests;
