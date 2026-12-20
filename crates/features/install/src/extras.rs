use prw_core::config::Settings;
use prw_types::statedir::StateDir;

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

    pub fn set(self, state_dir: &StateDir, on: bool) -> Result<Vec<String>, Error> {
        match (self, on) {
            (Extra::ReviewSkills, true) => {
                Ok(Skills::new(state_dir).install(&Extra::ask(true, &[]))?)
            }
            (Extra::ReviewSkills, false) => {
                Ok(Skills::new(state_dir).remove_links(false, Which::Review))
            }
            (Extra::WaitingPrs, on) => {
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

    pub fn listed_typed(state_dir: &StateDir) -> Vec<prw_answers::claudetool::Switch> {
        State::of(state_dir).words_typed(Skills::review_names())
    }

    pub fn words_typed(&self, review: Vec<String>) -> Vec<prw_answers::claudetool::Switch> {
        let one = |which: &str, on: bool, (yes, no): (&str, &str), how: Vec<String>| {
            prw_answers::claudetool::Switch {
                which: which.into(),
                on,
                status: if on { yes } else { no }.into(),
                how,
            }
        };
        vec![
            one(
                "review_skills",
                self.review_skills,
                ("Installed as your copy: your edits stay.", "Not installed."),
                review,
            ),
            one(
                "waiting_prs",
                self.waiting_prs,
                ("Claude lists your waiting PRs when it starts.", "Off."),
                vec![],
            ),
            one(
                "ticket_workflow",
                self.ticket_workflow,
                (
                    "Installed. Your own ticket-workflow skill holds the team rules (TEAM.md).",
                    "Not installed.",
                ),
                vec!["prw-ticket-workflow".to_string()],
            ),
        ]
    }

    pub fn listed(state_dir: &StateDir) -> serde_json::Value {
        State::of(state_dir).words(Skills::review_names())
    }

    pub fn words(&self, review: Vec<String>) -> serde_json::Value {
        json!(self.words_typed(review))
    }
}

#[cfg(test)]
#[path = "tests/extras.rs"]
mod tests;
