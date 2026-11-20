//! Who is on a ticket besides you, before your own PR, step or session: a teammate's open PR that names it, or a branch
//! on origin that names it (the check keeps those, `Branches::look`). The row says it in place of Start, and Start is
//! refused. A teammate's PR counts first.
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::branches::Branches;
use crate::prs::Pr;

/// The ticket `key` in the store `conn`, asked who is on it.
pub struct OnTicket<'a> {
    pub conn: &'a Connection,
    pub key: &'a str,
}

impl OnTicket<'_> {
    /// The refusal of a Start: a teammate's PR names the ticket. The branches are looked at when Start is pressed.
    pub fn teammate_pr(&self) -> Option<String> {
        let key = self.key;
        let (pr, author) = Pr::teammate(self.conn, key)?;
        Some(format!(
            "{key}: someone is on it, PR #{} by {author} in {} names it",
            pr.number, pr.repo
        ))
    }

    /// What the row says in place of Start, none when nobody is on the ticket: "PR #40 by ana" (a link to the PR) or
    /// "Branch feature/prj-2 on origin" (the hover names every repo and branch).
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
