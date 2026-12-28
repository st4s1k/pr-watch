use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::ended::Ended;
use crate::family::Family;
use crate::prs::TicketPrs;
use crate::question::Question;
use crate::step::Step;
use crate::ticket::Ticket;

const NAMES: [&str; 5] = ["Read", "Plan", "Build", "Test", "PR"];

pub struct WorkBar<'a> {
    pub conn: &'a Db,
    pub state_dir: &'a StateDir,
    pub prs: &'a TicketPrs,
}

impl WorkBar<'_> {
    fn place(step: Step) -> Option<usize> {
        match step {
            Step::Read | Step::Waits => Some(0),
            Step::Plan | Step::PlanReady => Some(1),
            Step::Build => Some(2),
            Step::Test => Some(3),
            Step::Pr
            | Step::Finishing
            | Step::Local
            | Step::MovingJira
            | Step::YourCall
            | Step::Done
            | Step::Over
            | Step::NotYours
            | Step::Stopped
            | Step::WaitingForGate => None,
        }
    }

    pub fn parts(step: Step, yours: bool) -> Option<Vec<Value>> {
        let at = Self::place(step)?;
        Some(
            NAMES
                .iter()
                .enumerate()
                .map(|(index, name)| {
                    let state = match index.cmp(&at) {
                        std::cmp::Ordering::Less => "done",
                        std::cmp::Ordering::Greater => "",
                        std::cmp::Ordering::Equal if step == Step::Waits => "",
                        std::cmp::Ordering::Equal if yours => "you",
                        std::cmp::Ordering::Equal => "run",
                    };
                    json!({"name": name, "state": state})
                })
                .collect(),
        )
    }

    fn yours(&self, key: &str, step: Step) -> bool {
        step == Step::PlanReady
            || Ticket::of(self.conn, key).is_parked()
            || Question::asked(self.conn, key).is_some()
            || Ended {
                state_dir: self.state_dir,
            }
            .of(self.conn, self.prs, key)
            .is_some()
    }

    pub fn of(&self, family: &Family) -> Option<Value> {
        let step_of = |key: &str| Ticket::of(self.conn, key).step();
        let worked = |step: Step| Self::place(step).is_some();
        let (key, step) = if family.subtasks().is_empty() {
            let key = family.key();
            (key, step_of(key)?)
        } else {
            family.subtasks().iter().find_map(|key| {
                step_of(key)
                    .filter(|step| *step != Step::Waits && worked(*step))
                    .map(|step| (key.as_str(), step))
            })?
        };
        let parts = Self::parts(step, self.yours(key, step))?;
        Some(json!({"key": key, "parts": parts}))
    }

    pub fn stop_ask(family: &Family) -> Value {
        let key = family.key();
        if family.subtasks().is_empty() {
            json!({"title": format!("Stop the session on {key}?"),
                "sub": prw_action::action::ButtonWord::TICKET_STOP_ONE})
        } else {
            json!({"title": format!("Stop the work on {key}?"),
                "sub": prw_action::action::ButtonWord::TICKET_STOP_MANY})
        }
    }
}

#[cfg(test)]
#[path = "tests/workbar.rs"]
mod tests;
