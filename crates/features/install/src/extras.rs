//! Settings › Claude Code's four switches, each one `prw install` flag: the review skills (`--skills`), the waiting-PRs
//! hook (`--session-list`), PR Watch's prw-ticket-workflow skill (`--ticket-workflow`) and the ticket board (`--ticket-board`).
//! On does what the flag does; off undoes it. The board needs the skill, so the board on turns the skill on and the skill
//! off turns the board off, but a developer's linked board is never touched. Your own `ticket-workflow` folder is never read,
//! moved or removed.
use prw_core::config::Settings;
use prw_core::statedir::StateDir;

use serde_json::json;

use crate::board::Board;
use crate::hook::Hook;
use crate::skills::{self, Skills, Which};
use crate::Error;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Extra {
    ReviewSkills,
    WaitingPrs,
    TicketWorkflow,
    TicketBoard,
}

impl Extra {
    pub fn parse(word: &str) -> Option<Extra> {
        Some(match word {
            "review_skills" => Extra::ReviewSkills,
            "waiting_prs" => Extra::WaitingPrs,
            "ticket_workflow" => Extra::TicketWorkflow,
            "ticket_board" => Extra::TicketBoard,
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
                let mut lines = Skills::new(state_dir).remove_links(false, Which::Optional);
                if Board::now() == Board::On {
                    lines.push(Board::remove(false)?);
                }
                Ok(lines)
            }
            (Extra::TicketBoard, true) => {
                let mut lines =
                    Skills::new(state_dir).install(&Extra::ask(false, &skills::OPTIONAL))?;
                lines.push(Board::install(false)?);
                Ok(lines)
            }
            (Extra::TicketBoard, false) => Ok(vec![Board::remove(false)?]),
        }
    }
}

/// How the four stand now.
pub struct State {
    pub review_skills: bool,
    pub waiting_prs: bool,
    pub ticket_workflow: bool,
    pub ticket_board: Board,
}

impl State {
    pub fn of(state_dir: &StateDir) -> State {
        let skills = Skills::new(state_dir);
        State {
            review_skills: skills.review_on(),
            waiting_prs: Hook::on(),
            ticket_workflow: skills.installed("prw-ticket-workflow"),
            ticket_board: Board::now(),
        }
    }
}
