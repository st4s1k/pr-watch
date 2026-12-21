use prw_core::jira::metadata::Transition;
use prw_core::jira::ticket::Ticket;
use prw_core::jira::Fail;
use prw_core::log;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::ticketkey::BadTicketKey;
use prw_types::TicketKey;

use crate::columns::Columns;
use crate::path::{self, Transitions};
use crate::read;
use crate::rules::moves::lowered;
use crate::standing::Slot;

pub use prw_jira::NOT_YET;

pub(crate) const EMPTY_NOTE: &str = "For QA is empty. Write the note, or does it need none?";
pub(crate) const REOPENED: &str = "Reopened";
pub(crate) const STUCK: &str = "Jira has no way";
pub(crate) const PAST: &str = "Nothing is left to move:";

fn transition<'a>(listed: &'a [Transition], status: &str) -> Option<&'a Transition> {
    listed
        .iter()
        .find(|one| path::plain(&one.to_name) == path::plain(status))
}

pub(crate) fn parse_key(key: &str) -> Result<TicketKey, Fail> {
    key.parse().map_err(|err: BadTicketKey| Fail::Failed {
        status: None,
        line: err.to_string(),
    })
}

pub(crate) enum Qa {
    Can,
    Cannot,
    Empty(String),
}

impl Qa {
    pub(crate) fn read(board: &dyn TicketBoard, story: &str) -> Result<Qa, Fail> {
        let story_key = parse_key(story)?;
        let page = format!("{}/browse/{story}", board.site());
        for comment in board.comments(&story_key)? {
            let Some(text) = prw_jira::Issue::status_text_of(&comment) else {
                continue;
            };
            let lines: Vec<String> = text
                .lines()
                .map(|line| line.trim().to_lowercase())
                .filter(|line| !line.is_empty())
                .collect();
            let after = |line: &str, label: &str| {
                line.strip_prefix(label)
                    .map(|rest| rest.trim_start_matches(':').trim().to_string())
            };
            let notes: Vec<String> = lines
                .iter()
                .enumerate()
                .filter_map(|(at, line)| {
                    let said = after(line, "can qa test it").or_else(|| after(line, "for qa"))?;
                    let said = if said.is_empty() {
                        lines.get(at + 1)?.clone()
                    } else {
                        said
                    };
                    Some(said)
                })
                .collect();
            let link = format!("{page}?focusedCommentId={}", comment.id);
            if notes.iter().all(|note| *note == NOT_YET.to_lowercase()) {
                return Ok(Qa::Empty(link));
            }
            let says_no = |note: &String| {
                let word = note.split(|c: char| !c.is_alphabetic()).next();
                matches!(word, Some("no" | "none" | "nothing" | "not"))
            };
            return Ok(if notes.iter().any(says_no) {
                Qa::Cannot
            } else {
                Qa::Can
            });
        }
        Ok(Qa::Empty(page))
    }
}

pub(crate) enum Note {
    Target(String),
    Empty(String),
}

impl Note {
    pub(crate) fn target(self, status: &str) -> String {
        match self {
            Note::Target(target) => target,
            Note::Empty(_) => status.to_string(),
        }
    }
}

pub(crate) struct Mover<'a> {
    pub(crate) board: &'a dyn TicketBoard,
}

impl Mover<'_> {
    pub(crate) fn to_status(
        &self,
        slot: Slot,
        status: &str,
        why: &str,
        columns: Option<&Columns>,
    ) -> Result<String, Fail> {
        let Slot { key, point } = slot;
        let ticket_key = parse_key(key)?;
        let ticket = self
            .board
            .read_ticket(&ticket_key, TicketScope::MoveState)?;
        let name = if ticket.status.name.is_empty() {
            "its status".to_string()
        } else {
            ticket.status.name.clone()
        };
        let category = &ticket.status.category;
        if path::plain(&name) == path::plain(status) {
            return Ok(format!("Already in {status}"));
        }
        if Columns::passed(columns, &name, category, status) {
            return Ok(format!("{PAST} it is in {name}, past {status}."));
        }
        if point == "start" && category != read::TODO {
            return Ok(format!("Left in {name}: not To Do"));
        }
        self.go(slot, &ticket_key, &name, &ticket, status, why)
    }

    fn go(
        &self,
        slot: Slot,
        ticket_key: &TicketKey,
        name: &str,
        ticket: &Ticket,
        status: &str,
        why: &str,
    ) -> Result<String, Fail> {
        let (board, key) = (self.board, slot.key);
        let offered = board.transitions(ticket_key)?;
        if let Some(chosen) = transition(&offered, status) {
            self.send(ticket_key, chosen)?;
            let moved = if chosen.to_name.is_empty() {
                status
            } else {
                &chosen.to_name
            };
            log::action(&format!(
                "{key}: moved to {moved} in Jira, {}",
                lowered(why)
            ));
            return Ok(format!("Moved to {moved}"));
        }
        let (project, kind) = Self::sort(key, ticket);
        let transitions = Transitions {
            board,
            project: &project,
            kind: &kind,
        };
        if let Some(route) = transitions.shortest(name, &offered, status)? {
            return self.walk(slot, name, offered, &route, status, why);
        }
        let targets: Vec<&str> = offered
            .iter()
            .filter(|one| !one.to_name.is_empty())
            .map(|one| one.to_name.as_str())
            .collect();
        let offers = if targets.is_empty() {
            format!("Jira offers no move from {name}.")
        } else {
            format!("Jira offers {} from {name}.", targets.join(", "))
        };
        Ok(format!("{STUCK} from {name} to {status}.\n{offers}"))
    }

    fn sort(key: &str, ticket: &Ticket) -> (String, String) {
        let project = if ticket.project.is_empty() {
            key.rsplit_once('-').map_or("", |p| p.0).to_string()
        } else {
            ticket.project.clone()
        };
        (project, ticket.issue_type.name.clone())
    }

    pub(crate) fn way(&self, key: &str, status: &str) -> Result<bool, Fail> {
        let board = self.board;
        let ticket_key = parse_key(key)?;
        let ticket = board.read_ticket(&ticket_key, TicketScope::MoveState)?;
        let offered = board.transitions(&ticket_key)?;
        if transition(&offered, status).is_some() {
            return Ok(true);
        }
        let (project, kind) = Self::sort(key, &ticket);
        let transitions = Transitions {
            board,
            project: &project,
            kind: &kind,
        };
        Ok(transitions
            .shortest(&ticket.status.name, &offered, status)?
            .is_some())
    }

    pub(crate) fn reopen(&self, key: &str) -> Result<String, Fail> {
        let ticket_key = parse_key(key)?;
        let ticket = self
            .board
            .read_ticket(&ticket_key, TicketScope::MoveState)?;
        let name = if ticket.status.name.is_empty() {
            "its status"
        } else {
            &ticket.status.name
        };
        if path::plain(name) == path::plain(REOPENED) {
            return Ok(format!("Already in {REOPENED}"));
        }
        if ticket.status.category != read::DONE {
            return Ok(format!("{key} is not done in Jira: it is in {name}"));
        }
        self.go(
            Slot {
                key,
                point: "reopen",
            },
            &ticket_key,
            name,
            &ticket,
            REOPENED,
            "you asked for it",
        )
    }

    fn send(&self, key: &TicketKey, chosen: &Transition) -> Result<(), Fail> {
        self.board.move_ticket(key, &chosen.id)
    }

    fn walk(
        &self,
        slot: Slot,
        from: &str,
        offers: Vec<Transition>,
        route: &[String],
        status: &str,
        why: &str,
    ) -> Result<String, Fail> {
        let key = slot.key;
        let ticket_key = parse_key(key)?;
        let (mut at, mut offered) = (from.to_string(), Some(offers));
        for step in route {
            let listed = match offered.take() {
                Some(listed) => listed,
                None => self.board.transitions(&ticket_key)?,
            };
            let chosen = transition(&listed, step).ok_or_else(|| Fail::Failed {
                status: None,
                line: format!("Jira no longer offers a move from {at} to {step}"),
            })?;
            self.send(&ticket_key, chosen)?;
            at = if chosen.to_name.is_empty() {
                step.clone()
            } else {
                chosen.to_name.clone()
            };
            let way = if Some(step) == route.last() {
                String::new()
            } else {
                format!("on its way to {status}, ")
            };
            log::action(&format!(
                "{key}: moved to {at} in Jira, {way}{}",
                lowered(why)
            ));
        }
        Ok(format!("Moved to {at}"))
    }
}

#[cfg(test)]
#[path = "tests/mover.rs"]
mod tests;
