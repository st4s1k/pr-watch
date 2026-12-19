use crate::decision::{Action, Decision, Start};

#[derive(Debug, PartialEq, Eq)]
pub struct NeedsIdle;

pub struct Planned<'a> {
    pub key: &'a str,
    pub fresh: bool,
    pub blocked: bool,
    pub by_hand: bool,
    pub room: usize,
    pub idle: Option<bool>,
}

impl Planned<'_> {
    pub fn decide(&self) -> Result<Decision, NeedsIdle> {
        let key = self.key.to_string();
        let action = if !self.fresh {
            None
        } else if self.blocked {
            (!self.by_hand).then_some(Action::WaitForSibling(key))
        } else if self.room == 0 || (self.by_hand && !self.idle.ok_or(NeedsIdle)?) {
            None
        } else {
            Some(Action::StartSession {
                key,
                start: Start::Plan,
            })
        };
        Ok(Decision {
            changes: Vec::new(),
            actions: action.into_iter().collect(),
        })
    }
}

pub const RETRY_WAIT: i64 = 10 * 60;
pub const FAILED_START_NOTE: &str = "start-failed";

pub fn retry_waits(failed_at: Option<i64>, now: i64) -> bool {
    failed_at.is_some_and(|at| now < at + RETRY_WAIT)
}

pub struct Ready<'a> {
    pub key: &'a str,
    pub held: bool,
    pub failed_at: Option<i64>,
    pub now: i64,
}

impl Ready<'_> {
    pub fn decide(&self) -> Decision {
        Decision {
            changes: Vec::new(),
            actions: (!self.held && !retry_waits(self.failed_at, self.now))
                .then(|| Action::StartSession {
                    key: self.key.to_string(),
                    start: Start::Build,
                })
                .into_iter()
                .collect(),
        }
    }
}

#[cfg(test)]
#[path = "tests/auto.rs"]
mod tests;
