use prw_store::store::Connection;
use serde_json::{json, Value};

use crate::branches::Branches;
use crate::prs::Pr;

pub struct OnTicket<'a> {
    pub conn: &'a Connection,
    pub key: &'a str,
}

impl OnTicket<'_> {
    pub fn teammate_pr(&self) -> Option<String> {
        let key = self.key;
        let (pr, author) = Pr::teammate(self.conn, key)?;
        Some(format!(
            "{key}: someone is on it, PR #{} by {author} in {} names it",
            pr.number, pr.repo
        ))
    }

    pub fn line(&self) -> Option<Value> {
        if let Some((pr, author)) = Pr::teammate(self.conn, self.key) {
            return Some(json!({"kind": "teammate", "tone": "",
            "text": format!("PR #{} by {author}", pr.number), "href": format!("#{}/{}", pr.repo, pr.number)}));
        }
        let found = Branches::kept_for(self.conn, self.key);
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
