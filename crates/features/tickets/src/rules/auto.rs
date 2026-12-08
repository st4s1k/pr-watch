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

pub struct Ready<'a> {
    pub key: &'a str,
    pub held: bool,
}

impl Ready<'_> {
    pub fn decide(&self) -> Decision {
        Decision {
            changes: Vec::new(),
            actions: (!self.held)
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
