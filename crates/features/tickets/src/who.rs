use prw_store::store::Db;
use serde_json::{json, Value};

use crate::branches::Branches;
use crate::prs::TicketPrs;

pub struct OnTicket<'a> {
    pub prs: &'a TicketPrs,
    pub key: &'a str,
}

impl OnTicket<'_> {
    pub fn teammate_pr(&self) -> Option<String> {
        let key = self.key;
        let (pr, author) = self.prs.teammate(key)?;
        Some(format!(
            "{key}: someone is on it, PR #{} by {author} in {} names it",
            pr.number, pr.repo
        ))
    }

    pub fn line(&self, conn: &Db) -> Option<Value> {
        if let Some((pr, author)) = self.prs.teammate(self.key) {
            return Some(json!({"kind": "teammate", "tone": "",
            "text": format!("PR #{} by {author}", pr.number), "href": format!("#{}/{}", pr.repo, pr.number)}));
        }
        let found = Branches::kept_for(conn, self.key);
        let first = found.first()?;
        let branch = first
            .split_once(": ")
            .map_or(first.as_str(), |(_, branch)| branch);
        Some(
            json!({"kind": "branch", "tone": "", "text": format!("Branch {branch} on origin"),
        "title": found.join(" · ")}),
        )
    }
}
