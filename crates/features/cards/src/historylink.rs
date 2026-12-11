use std::collections::{HashMap, HashSet};

use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_store::claimed;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::ticketkey::TicketKey;
use serde_json::Value;

use crate::prlinks::{Link, PrLinks, SprintPick, NO_SPRINT};

const CHUNK: usize = 100;

struct TicketPlace {
    story: String,
    sprint: String,
}

pub struct HistoryLink<'a> {
    pub conn: &'a Db,
    pub board: Option<&'a dyn TicketBoard>,
}

impl HistoryLink<'_> {
    pub fn run(&self, found: &Value) -> Result<(), Failure> {
        let read = claimed::Claims(self.conn).read();
        let links = PrLinks(self.conn);
        for pr in found["prs"].as_array().into_iter().flatten() {
            let Some(key) = pr["key"].as_str().filter(|k| !k.is_empty()) else {
                continue;
            };
            match links.get(key)? {
                None => {
                    let ticket = pr["ticket"].as_str().unwrap_or("");
                    links.put(&Self::link(key, ticket, read.as_ref()))?;
                }
                Some(link) => Self::fill(&links, &link, read.as_ref())?,
            }
        }
        if let Some(board) = self.board {
            Self::fetch_missing(&links, read.as_ref(), board)?;
        }
        Ok(())
    }

    fn fetch_missing(
        links: &PrLinks,
        read: Option<&Value>,
        board: &dyn TicketBoard,
    ) -> Result<(), Failure> {
        let in_read: HashSet<&str> = read
            .into_iter()
            .flat_map(claimed::rows)
            .filter_map(|row| row["key"].as_str().filter(|k| !k.is_empty()))
            .collect();
        let mut by_ticket: HashMap<String, Vec<String>> = HashMap::new();
        let mut missing: Vec<TicketKey> = Vec::new();
        for link in links.all()? {
            if link.ticket.is_empty()
                || !link.sprint.is_empty()
                || in_read.contains(link.ticket.as_str())
            {
                continue;
            }
            let Ok(key) = link.ticket.parse::<TicketKey>() else {
                continue;
            };
            let entry = by_ticket.entry(link.ticket);
            if matches!(entry, std::collections::hash_map::Entry::Vacant(_)) {
                missing.push(key);
            }
            entry.or_default().push(link.pr);
        }
        for chunk in missing.chunks(CHUNK) {
            for item in board.read_tickets(chunk, TicketScope::Sprints) {
                let Some(prs) = by_ticket.get(item.key.as_str()) else {
                    continue;
                };
                match item.result {
                    Ok(Some(ticket)) => {
                        let sprint =
                            SprintPick::from_sprints(ticket.sprints.as_deref().unwrap_or(&[]))
                                .map_or_else(|| NO_SPRINT.to_string(), |one| one.to_string());
                        let story = ticket
                            .parent
                            .as_ref()
                            .filter(|_| ticket.issue_type.subtask)
                            .map_or("", |one| one.key.as_str());
                        for pr in prs {
                            links.fill(pr, story, &sprint)?;
                        }
                    }
                    Ok(None) => {
                        for pr in prs {
                            links.fill(pr, "", NO_SPRINT)?;
                        }
                    }
                    Err(_) => {}
                }
            }
        }
        Ok(())
    }

    fn link(key: &str, ticket: &str, read: Option<&Value>) -> Link {
        let place = Self::ticket_place(read, ticket);
        Link {
            pr: key.to_string(),
            ticket: ticket.to_string(),
            story: place.story,
            sprint: place.sprint,
        }
    }

    fn fill(links: &PrLinks, link: &Link, read: Option<&Value>) -> Result<(), Failure> {
        if link.ticket.is_empty() || !link.sprint.is_empty() {
            return Ok(());
        }
        let place = Self::ticket_place(read, &link.ticket);
        if place.sprint.is_empty() {
            return Ok(());
        }
        links.fill(&link.pr, &place.story, &place.sprint)
    }

    fn ticket_place(read: Option<&Value>, ticket: &str) -> TicketPlace {
        let Some(read) = read.filter(|_| !ticket.is_empty()) else {
            return TicketPlace {
                story: String::new(),
                sprint: String::new(),
            };
        };
        let row = claimed::rows(read).find(|row| row["key"].as_str() == Some(ticket));
        let story = row.and_then(claimed::story_in).unwrap_or("").to_string();
        let story_row = (!story.is_empty())
            .then(|| claimed::rows(read).find(|one| one["key"].as_str() == Some(story.as_str())))
            .flatten();
        let sprint = row
            .and_then(SprintPick::of)
            .or_else(|| story_row.and_then(SprintPick::of))
            .map_or_else(String::new, |one| one.to_string());
        TicketPlace { story, sprint }
    }
}

#[cfg(test)]
#[path = "tests/historylink.rs"]
mod tests;
