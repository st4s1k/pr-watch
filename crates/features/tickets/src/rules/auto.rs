use crate::decision::{Action, Decision, Start};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoCategory {
    Todo,
    Progress,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoFresh {
    Seen,
    Open,
    SiblingBlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JiraHold {
    Clear,
    Held,
}

pub struct AutoRow<'a> {
    pub key: &'a str,
    pub parent: Option<&'a str>,
    pub story: Option<&'a str>,
    pub mine: bool,
    pub category: AutoCategory,
    pub active_sprint: bool,
    pub blockers: Vec<&'a str>,
    pub jira_hold: JiraHold,
    pub freshness: AutoFresh,
    pub nobody_on_progress: bool,
}

pub struct AutoPlan<'a> {
    pub rows: &'a [AutoRow<'a>],
}

impl AutoPlan<'_> {
    pub fn ordinal(n: usize) -> String {
        let end = match (n % 100, n % 10) {
            (11..=13, _) => "th",
            (_, 1) => "st",
            (_, 2) => "nd",
            (_, 3) => "rd",
            _ => "th",
        };
        format!("{n}{end}")
    }

    pub fn is_busy(step_id: &str) -> bool {
        matches!(
            step_id,
            "read" | "plan" | "plan_ready" | "build" | "test" | "waiting_for_gate"
        )
    }

    pub fn room(most: usize, busy: usize) -> usize {
        most.saturating_sub(busy)
    }

    fn parent_of(&self, key: &str) -> Option<&str> {
        self.rows
            .iter()
            .find(|row| row.key == key)
            .and_then(|row| row.parent)
    }

    pub fn blocked_outside(&self, row: &AutoRow<'_>) -> bool {
        row.blockers
            .iter()
            .any(|blocker| row.story.is_none() || self.parent_of(blocker) != row.story)
    }

    pub fn plannable(&self, row: &AutoRow<'_>) -> bool {
        row.mine
            && matches!(row.category, AutoCategory::Todo | AutoCategory::Progress)
            && row.active_sprint
            && row.jira_hold == JiraHold::Clear
            && !self.blocked_outside(row)
            && !self.rows.iter().any(|other| other.parent == Some(row.key))
    }

    pub fn can_queue(enabled: bool, read_ok: bool) -> bool {
        enabled && read_ok
    }

    pub fn queue(&self) -> Vec<String> {
        self.rows
            .iter()
            .filter(|row| {
                !row.key.is_empty()
                    && self.plannable(row)
                    && row.freshness == AutoFresh::Open
                    && (row.category != AutoCategory::Progress || row.nobody_on_progress)
            })
            .map(|row| row.key.to_string())
            .collect()
    }
}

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

pub fn retry_waits(failed_at: Option<i64>, now: i64) -> bool {
    failed_at.is_some_and(|at| now < at + RETRY_WAIT)
}

#[derive(Clone, Copy)]
pub struct ReadyTicket<'a> {
    pub key: &'a str,
    pub step_id: &'a str,
}

pub struct Ready<'a> {
    pub key: &'a str,
    pub held: bool,
    pub failed_at: Option<i64>,
    pub now: i64,
}

impl Ready<'_> {
    pub fn sorted_keys<'r>(tickets: impl Iterator<Item = ReadyTicket<'r>>) -> Vec<String> {
        let mut keys: Vec<String> = tickets
            .filter(|ticket| ticket.step_id == "plan_ready")
            .map(|ticket| ticket.key.to_string())
            .collect();
        keys.sort();
        keys
    }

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
