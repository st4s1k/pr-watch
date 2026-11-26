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
