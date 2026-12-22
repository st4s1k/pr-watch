use serde_json::{json, Value};

use crate::decision::{Action, Change, Decision, Start};
use crate::rules::auto::retry_waits;
use crate::step::Step;

pub const NOTE: &str = "session-ended";
pub const SESSION_STEPS: [Step; 4] = [Step::Read, Step::Plan, Step::Build, Step::Test];

pub fn source(key: &str) -> String {
    format!("session-ended:{key}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadPresence {
    Missing,
    NotMine,
    Mine,
}

pub struct OverCheck {
    pub read: ReadPresence,
    pub done_in_jira: bool,
    pub delivered_status: bool,
    pub pr_delivered: bool,
}

impl OverCheck {
    pub fn over(&self) -> bool {
        self.read != ReadPresence::Mine
            || self.done_in_jira
            || self.delivered_status
            || self.pr_delivered
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    AbsentOrLive,
    Ended { done_since: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndedBlock {
    None,
    MayBeLive,
    QuestionOpen,
    Parked,
}

pub struct EndedEligibility {
    pub step: Option<Step>,
    pub block: EndedBlock,
    pub session: SessionState,
    pub over: bool,
}

impl EndedEligibility {
    pub fn step_can_end(step: Option<Step>) -> bool {
        step.is_some_and(|step| SESSION_STEPS.contains(&step))
    }

    pub fn can_check_over(&self) -> bool {
        Self::step_can_end(self.step)
            && self.block == EndedBlock::None
            && matches!(self.session, SessionState::Ended { done_since: false })
    }

    pub fn eligible(&self) -> bool {
        self.can_check_over() && !self.over
    }

    pub fn line(last: LastEnd) -> Option<Value> {
        let title = match last {
            LastEnd::None => return None,
            LastEnd::First | LastEnd::Second => {
                "Its session ended with no Stop of yours. Resume goes on from its plan"
            }
            LastEnd::Unread => {
                "Its session ended, and PR Watch cannot read it any more. Resume starts a new one"
            }
        };
        Some(json!({
            "kind": "ended",
            "tone": "you",
            "text": "Its session ended",
            "title": title
        }))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ResumeOutcome {
    Ready,
    Missing,
    OnIt(String),
}

pub struct ResumeGuard<'a> {
    pub eligible: bool,
    pub on_it: Option<&'a str>,
}

impl ResumeGuard<'_> {
    pub fn decide(&self) -> ResumeOutcome {
        if !self.eligible {
            ResumeOutcome::Missing
        } else if let Some(line) = self.on_it {
            ResumeOutcome::OnIt(line.to_string())
        } else {
            ResumeOutcome::Ready
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastEnd {
    None,
    First,
    Second,
    Unread,
}

pub struct Ending<'a> {
    pub key: &'a str,
    pub last: LastEnd,
    pub noted: bool,
    pub again: bool,
    pub parked: bool,
    pub failed_at: Option<i64>,
    pub now: i64,
}

impl Ending<'_> {
    pub fn decide(&self) -> Decision {
        let key = self.key.to_string();
        match self.last {
            LastEnd::None if self.noted => Decision {
                changes: vec![Change::Clear { kind: NOTE, key }],
                actions: vec![Action::Recovered(source(self.key))],
            },
            LastEnd::Second if !self.noted => {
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
            LastEnd::First
                if self.again && !self.parked && !retry_waits(self.failed_at, self.now) =>
            {
                Decision {
                    changes: Vec::new(),
                    actions: vec![Action::StartSession {
                        key,
                        start: Start::Again,
                    }],
                }
            }
            LastEnd::None | LastEnd::First | LastEnd::Second | LastEnd::Unread => {
                Decision::default()
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/ended.rs"]
mod tests;
