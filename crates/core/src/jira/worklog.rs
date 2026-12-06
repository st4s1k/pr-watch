use serde_json::{json, Value};

use super::adf;
use crate::clock;

#[derive(Debug, PartialEq, Eq)]
pub enum Wrote {
    Posted(String),
    AlreadyThere(String),
}

pub struct Worklog<'a> {
    pub seconds: i64,
    pub began: i64,
    pub comment: &'a str,
}

impl Worklog<'_> {
    pub fn started(&self) -> String {
        format!(
            "{}.000+0000",
            clock::stamp(self.began).trim_end_matches('Z')
        )
    }

    pub fn body(&self) -> Value {
        let mut body = json!({"timeSpentSeconds": self.seconds, "started": self.started()});
        if !self.comment.is_empty() {
            body["comment"] = adf::to_adf(self.comment);
        }
        body
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorklogEntry {
    pub seconds: i64,
    pub began: i64,
    pub comment: Value,
}

impl WorklogEntry {
    pub fn with_text(seconds: i64, began: i64, comment: &str) -> Self {
        let comment = if comment.is_empty() {
            Value::Null
        } else {
            adf::to_adf(comment)
        };
        Self {
            seconds,
            began,
            comment,
        }
    }

    pub fn started(&self) -> String {
        format!(
            "{}.000+0000",
            clock::stamp(self.began).trim_end_matches('Z')
        )
    }

    pub fn body(&self) -> Value {
        let mut body = json!({"timeSpentSeconds": self.seconds, "started": self.started()});
        if !self.comment.is_null() {
            body["comment"] = self.comment.clone();
        }
        body
    }

    pub fn preview(&self, key: &str) -> String {
        format!(
            "POST /rest/api/3/issue/{key}/worklog\ntimeSpentSeconds: {}\nstarted: {}\n{}\n",
            self.seconds,
            self.started(),
            serde_json::to_string_pretty(&self.body()).unwrap_or_default()
        )
    }
}
