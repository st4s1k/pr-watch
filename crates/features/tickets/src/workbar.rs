//! The five-step bar of a started ticket on My tickets (Read, Plan, Build, Test, PR): where its work stands, from the
//! kept step. A story shows the bar of the subtask being worked. A ticket whose PR is open, or whose work is over,
//! has none: its PRs say where it is, on My PRs.
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::ended::Ended;
use crate::family::Family;
use crate::question::Question;
use crate::step::Step;
use crate::ticket::Ticket;

/// The parts of the bar, in order.
const NAMES: [&str; 5] = ["Read", "Plan", "Build", "Test", "PR"];

/// The bar of the ticket a family works on, read from `conn` and `state_dir`.
pub struct WorkBar<'a> {
    pub conn: &'a Connection,
    pub state_dir: &'a StateDir,
}

impl WorkBar<'_> {
    /// The part `step` stands on, none for a step after the PR or one with no work: those have no bar.
    fn place(step: Step) -> Option<usize> {
        match step {
            // waiting for a subtask is before reading: nothing is done yet
            Step::Read | Step::Waits => Some(0),
            Step::Plan | Step::PlanReady => Some(1),
            Step::Build => Some(2),
            Step::Test => Some(3),
            Step::Pr
            | Step::Finishing
            | Step::MovingJira
            | Step::Done
            | Step::Over
            | Step::NotYours
            | Step::Stopped => None,
        }
    }

    /// The five parts for `step`: those before it done, its own running (`"you"` when the ticket waits for you, none
    /// while it waits for a subtask), the rest to come. None for a step with no bar.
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

    /// True when the ticket waits for you: its plan is ready, a question is open, or its session ended.
    fn yours(&self, key: &str, step: Step) -> bool {
        step == Step::PlanReady
            || Question::asked(self.conn, key).is_some()
            || Ended {
                state_dir: self.state_dir,
            }
            .of(self.conn, key)
            .is_some()
    }

    /// The ticket worked in `family` and its bar: the first subtask at a working step, else the ticket itself while it
    /// has no subtask. `{"key", "parts"}`, none when nothing is worked.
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

    /// What Stop asks before it ends the work of `family`. There is no PR to name: this ticket has none. A story has no
    /// session: Stop ends the subtask that runs and lets the waiting ones go (`StoryStart::stop`), and the question says so.
    pub fn stop_ask(family: &Family) -> Value {
        let key = family.key();
        if family.subtasks().is_empty() {
            json!({"title": format!("Stop the session on {key}?"),
                "sub": "Its session ends. Its branch, worktree and plan stay."})
        } else {
            json!({"title": format!("Stop the work on {key}?"),
                "sub": "The subtask that runs ends its session. The ones waiting are dropped and never start. \
                    Branches, worktrees and plans stay."})
        }
    }
}

#[cfg(test)]
#[path = "tests/workbar.rs"]
mod tests;
