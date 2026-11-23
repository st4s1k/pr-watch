//! Settings › Claude Code's three switches, each one `prw install` flag: the review skills (`--skills`), the waiting-PRs
//! hook (`--session-list`) and PR Watch's prw-ticket-workflow skill (`--ticket-workflow`). On does what the flag does;
//! off undoes it. Your own `ticket-workflow` folder is never read, moved or removed.
use prw_core::config::Settings;
use prw_core::statedir::StateDir;

use serde_json::json;

use crate::hook::Hook;
use crate::skills::{self, Skills, Which};
use crate::Error;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Extra {
    ReviewSkills,
    WaitingPrs,
    TicketWorkflow,
}

impl Extra {
    pub fn parse(word: &str) -> Option<Extra> {
        Some(match word {
            "review_skills" => Extra::ReviewSkills,
            "waiting_prs" => Extra::WaitingPrs,
            "ticket_workflow" => Extra::TicketWorkflow,
            _ => return None,
        })
    }

    fn ask<'a>(review: bool, extras: &'a [&'a str]) -> skills::Ask<'a> {
        skills::Ask {
            force: false,
            dry: false,
            review,
            extras,
        }
    }

    /// `extra` on or off; the lines of what was done, or why it was not.
    pub fn set(self, state_dir: &StateDir, on: bool) -> Result<Vec<String>, Error> {
        match (self, on) {
            (Extra::ReviewSkills, true) => {
                Ok(Skills::new(state_dir).install(&Extra::ask(true, &[]))?)
            }
            (Extra::ReviewSkills, false) => {
                Ok(Skills::new(state_dir).remove_links(false, Which::Review))
            }
            (Extra::WaitingPrs, on) => {
                // the hook first: a file Claude Code's settings refuse leaves the switch as it was
                let done = Hook::new(state_dir).change(!on, false)?;
                Settings::put(state_dir, &["session_list"], json!(on))?;
                Ok(vec![format!("waiting-PRs hook: {}", done.status)])
            }
            (Extra::TicketWorkflow, true) => {
                Ok(Skills::new(state_dir).install(&Extra::ask(false, &skills::OPTIONAL))?)
            }
            (Extra::TicketWorkflow, false) => {
                Ok(Skills::new(state_dir).remove_links(false, Which::Optional))
            }
        }
    }
}

/// How the three stand now.
pub struct State {
    pub review_skills: bool,
    pub waiting_prs: bool,
    pub ticket_workflow: bool,
}

impl State {
    pub fn of(state_dir: &StateDir) -> State {
        let skills = Skills::new(state_dir);
        State {
            review_skills: skills.review_on(),
            waiting_prs: Hook::on(),
            ticket_workflow: skills.installed("prw-ticket-workflow"),
        }
    }

    /// The three switches as Settings lists them, `[{which, on, status, how}]`: how each stands, the words under it, and the
    /// skills whose "How it works" it has.
    pub fn listed(state_dir: &StateDir) -> serde_json::Value {
        State::of(state_dir).words(Skills::review_names())
    }

    /// The same for the state as it is, `review` being the skills of the first switch.
    pub fn words(&self, review: Vec<String>) -> serde_json::Value {
        let now = self;
        let one = |which: &str, on: bool, (yes, no): (&str, &str), how: Vec<String>| json!({"which": which, "on": on, "status": if on { yes } else { no }, "how": how});
        json!([
            one(
                "review_skills",
                now.review_skills,
                ("Installed as your copy: your edits stay.", "Not installed."),
                review
            ),
            one(
                "waiting_prs",
                now.waiting_prs,
                ("Claude lists your waiting PRs when it starts.", "Off."),
                vec![]
            ),
            one(
                "ticket_workflow",
                now.ticket_workflow,
                (
                    "Installed. Your own ticket-workflow skill holds the team rules (TEAM.md).",
                    "Not installed."
                ),
                vec!["prw-ticket-workflow".to_string()]
            ),
        ])
    }
}

#[cfg(test)]
#[path = "tests/extras.rs"]
mod tests;
