//! Time worked on a ticket, as Jira's worklog: its request, and what the post came to.
use serde_json::{json, Value};

use super::adf;
use crate::clock;

/// What a worklog's post came to when it did not fail: sent now, or found there already (a fail is the `Err`).
/// The id is the worklog's.
#[derive(Debug, PartialEq, Eq)]
pub enum Wrote {
    Posted(String),
    AlreadyThere(String),
}

/// Time worked: the seconds, when they began, and the words about them (a small markdown, or none).
pub struct Worklog<'a> {
    pub seconds: i64,
    pub began: i64,
    pub comment: &'a str,
}

impl Worklog<'_> {
    /// Jira's time shape for when the work began: `2026-11-04T10:00:00.000+0000`.
    pub fn started(&self) -> String {
        format!(
            "{}.000+0000",
            clock::stamp(self.began).trim_end_matches('Z')
        )
    }

    /// The worklog's request body.
    pub fn body(&self) -> Value {
        let mut body = json!({"timeSpentSeconds": self.seconds, "started": self.started()});
        if !self.comment.is_empty() {
            body["comment"] = adf::to_adf(self.comment);
        }
        body
    }
}
