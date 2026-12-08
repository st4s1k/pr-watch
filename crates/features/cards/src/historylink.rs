use prw_store::claimed;
use prw_store::store::Connection;
use prw_types::failure::Failure;
use serde_json::Value;

use crate::prlinks::{Link, PrLinks, SprintPick};

pub struct HistoryLink<'a> {
    pub conn: &'a Connection,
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
        Ok(())
    }

    fn link(key: &str, ticket: &str, read: Option<&Value>) -> Link {
        let (story, sprint) = Self::ticket_place(read, ticket);
        Link {
            pr: key.to_string(),
            ticket: ticket.to_string(),
            story,
            sprint,
        }
    }

    fn fill(links: &PrLinks, link: &Link, read: Option<&Value>) -> Result<(), Failure> {
        if link.ticket.is_empty() || !link.sprint.is_empty() {
            return Ok(());
        }
        let (story, sprint) = Self::ticket_place(read, &link.ticket);
        if sprint.is_empty() {
            return Ok(());
        }
        links.fill(&link.pr, &story, &sprint)
    }

    fn ticket_place(read: Option<&Value>, ticket: &str) -> (String, String) {
        let Some(read) = read.filter(|_| !ticket.is_empty()) else {
            return (String::new(), String::new());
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
        (story, sprint)
    }
}

#[cfg(test)]
#[path = "tests/historylink.rs"]
mod tests;
