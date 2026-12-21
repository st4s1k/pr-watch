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

pub struct MissingLinks {
    by_ticket: HashMap<String, Vec<String>>,
    missing: Vec<TicketKey>,
}

impl MissingLinks {
    pub fn is_empty(&self) -> bool {
        self.missing.is_empty()
    }
}

pub struct LinkFill {
    pr: String,
    story: String,
    sprint: String,
}

pub struct HistoryLink<'a> {
    pub conn: &'a Db,
    pub board: Option<&'a dyn TicketBoard>,
}

impl HistoryLink<'_> {
    pub fn run(&self, found: &Value) -> Result<(), Failure> {
        Self::sync_local(self.conn, found)?;
        if let Some(board) = self.board {
            let missing = Self::missing_tickets(self.conn)?;
            if !missing.is_empty() {
                let fills = Self::fetch_tickets(board, &missing);
                Self::apply_fills(self.conn, &fills)?;
            }
        }
        Ok(())
    }

    pub fn sync_local(conn: &Db, found: &Value) -> Result<bool, Failure> {
        let read = claimed::Claims(conn).read();
        let links = PrLinks(conn);
        let mut wrote = false;
        for pr in found["prs"].as_array().into_iter().flatten() {
            let Some(key) = pr["key"].as_str().filter(|k| !k.is_empty()) else {
                continue;
            };
            match links.get(key)? {
                None => {
                    let ticket = pr["ticket"].as_str().unwrap_or("");
                    links.put(&Self::link(key, ticket, read.as_deref()))?;
                    wrote = true;
                }
                Some(link) => wrote |= Self::fill(&links, &link, read.as_deref())?,
            }
        }
        Ok(wrote)
    }

    pub fn missing_tickets(conn: &Db) -> Result<MissingLinks, Failure> {
        let read = claimed::Claims(conn).read();
        let links = PrLinks(conn);
        let in_read: HashSet<&str> = read
            .as_deref()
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
        Ok(MissingLinks { by_ticket, missing })
    }

    pub fn fetch_tickets(board: &dyn TicketBoard, missing: &MissingLinks) -> Vec<LinkFill> {
        let mut fills = Vec::new();
        for chunk in missing.missing.chunks(CHUNK) {
            for item in board.read_tickets(chunk, TicketScope::Sprints) {
                let Some(prs) = missing.by_ticket.get(item.key.as_str()) else {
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
                            fills.push(LinkFill {
                                pr: pr.clone(),
                                story: story.to_string(),
                                sprint: sprint.clone(),
                            });
                        }
                    }
                    Ok(None) => {
                        for pr in prs {
                            fills.push(LinkFill {
                                pr: pr.clone(),
                                story: String::new(),
                                sprint: NO_SPRINT.to_string(),
                            });
                        }
                    }
                    Err(_) => {}
                }
            }
        }
        fills
    }

    pub fn apply_fills(conn: &Db, fills: &[LinkFill]) -> Result<(), Failure> {
        let links = PrLinks(conn);
        for fill in fills {
            links.fill(&fill.pr, &fill.story, &fill.sprint)?;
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

    fn fill(links: &PrLinks, link: &Link, read: Option<&Value>) -> Result<bool, Failure> {
        if link.ticket.is_empty() || !link.sprint.is_empty() {
            return Ok(false);
        }
        let place = Self::ticket_place(read, &link.ticket);
        if place.sprint.is_empty() {
            return Ok(false);
        }
        links.fill(&link.pr, &place.story, &place.sprint)?;
        Ok(true)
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
