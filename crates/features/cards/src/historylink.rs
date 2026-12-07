use prw_core::prreads::PrReads;
use prw_pr::read::Node;
use prw_store::claimed;
use prw_store::keep;
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::prlinks::{Link, PrLinks, SprintPick};

const UNREAD_KEY: &str = "history-unread";
const TRIES: u64 = 3;

pub struct HistoryLink<'a> {
    pub conn: &'a Connection,
    pub reads: &'a dyn PrReads,
    pub round: i64,
}

impl HistoryLink<'_> {
    pub fn run(&self, found: &Value) -> Result<(), Failure> {
        let read = claimed::Claims(self.conn).read();
        let links = PrLinks(self.conn);
        let mut unread = self.unread();
        for pr in found["prs"].as_array().into_iter().flatten() {
            let Some(key) = pr["key"].as_str().filter(|k| !k.is_empty()) else {
                continue;
            };
            match links.get(key)? {
                None => {
                    let failed = &unread[key];
                    if failed["tries"].as_u64() >= Some(TRIES)
                        || failed["round"].as_i64() == Some(self.round)
                    {
                        continue;
                    }
                    match self.branch_of(key, pr) {
                        Some(branch) => {
                            links.put(&Self::link(key, pr, &branch, read.as_ref()))?;
                        }
                        None => self.keep_failure(&mut unread, key, found, pr)?,
                    }
                }
                Some(link) => Self::fill(&links, &link, read.as_ref())?,
            }
        }
        Ok(())
    }

    fn unread(&self) -> Value {
        keep::Keep::on(self.conn)
            .serve_get(UNREAD_KEY)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({}))
    }

    fn keep_failure(
        &self,
        unread: &mut Value,
        key: &str,
        found: &Value,
        pr: &Value,
    ) -> Result<(), Failure> {
        let host = pr["host"].as_str().unwrap_or("");
        let answering = found["at"][host]
            .as_str()
            .and_then(clock::parse)
            .is_some_and(|at| at >= self.round);
        let tries = unread[key]["tries"].as_u64().unwrap_or(0) + u64::from(answering);
        unread[key] = json!({"tries": tries, "round": self.round});
        keep::Keep::on(self.conn).serve_put(UNREAD_KEY, &unread.to_string())
    }

    fn branch_of(&self, key: &str, pr: &Value) -> Option<String> {
        let url = pr["url"].as_str().unwrap_or("");
        let host = pr["host"].as_str().unwrap_or("");
        let (repo, number) = Repo::pull_of(url).or_else(|| {
            let (repo, number) = PrKey::parts_of(key);
            Some((Repo::at(host, repo.parse().ok()?), number))
        })?;
        let fields = self.reads.pr_fields(&repo, number, "headRefName").ok()?;
        Some(fields["headRefName"].as_str().unwrap_or("").to_string())
    }

    fn link(key: &str, pr: &Value, branch: &str, read: Option<&Value>) -> Link {
        let title = pr["title"].as_str().unwrap_or("");
        let ticket = Node::ticket_in(branch, title, "")
            .as_ref()
            .map(TicketKey::to_string)
            .unwrap_or_default();
        let (story, sprint) = Self::ticket_place(read, &ticket);
        Link {
            pr: key.to_string(),
            ticket,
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
