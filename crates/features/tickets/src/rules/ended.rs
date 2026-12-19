use serde_json::json;

use crate::decision::{Action, Change, Decision, Start};
use crate::rules::auto::retry_waits;

pub const NOTE: &str = "session-ended";

pub fn source(key: &str) -> String {
    format!("session-ended:{key}")
}

pub struct Ending<'a> {
    pub key: &'a str,
    pub restarted: Option<bool>,
    pub noted: bool,
    pub again: bool,
    pub parked: bool,
    pub failed_at: Option<i64>,
    pub now: i64,
}

impl Ending<'_> {
    pub fn decide(&self) -> Decision {
        let key = self.key.to_string();
        match self.restarted {
            None if self.noted => Decision {
                changes: vec![Change::Clear { kind: NOTE, key }],
                actions: vec![Action::Recovered(source(self.key))],
            },
            Some(true) if !self.noted => {
                let what = format!("{key}: its session ended a second time");
                Decision {
                    changes: vec![Change::Note {
                        kind: NOTE,
                        key,
                        value: json!(1),
                    }],
                    actions: vec![
                        Action::Report {
                            source: source(self.key),
                            what: what.clone(),
                            detail: "PR Watch started it again once. Resume on its row goes on from its plan.".into(),
                            hint: None,
                        },
                        Action::Log(what),
                    ],
                }
            }
            Some(false) if self.again && !self.parked && !retry_waits(self.failed_at, self.now) => {
                Decision {
                    changes: Vec::new(),
                    actions: vec![Action::StartSession {
                        key,
                        start: Start::Again,
                    }],
                }
            }
            _ => Decision::default(),
        }
    }
}

#[cfg(test)]
#[path = "tests/ended.rs"]
mod tests;
