//! Who is on a ticket besides you, before your own PR, step or session: a teammate's open PR that names it, or a branch
//! on origin that names it (the check keeps those, `branches::look`). The row says it in place of Start, and Start is
//! refused. A teammate's PR counts first.
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::{branches, prs};

/// The refusal of a Start: a teammate's PR names `key`. The branches are looked at when Start is pressed.
pub fn teammate_pr(conn: &Connection, key: &str) -> Option<String> {
    let (pr, author) = prs::teammate(conn, key)?;
    Some(format!(
        "{key}: someone is on it, PR #{} by {author} in {} names it",
        pr.number, pr.repo
    ))
}

/// What the row says in place of Start, none when nobody is on `key`: "PR #40 by ana" (a link to the PR) or "Branch
/// feature/api-2 on origin" (the hover names every repo and branch).
pub fn line(conn: &Connection, key: &str) -> Option<Value> {
    if let Some((pr, author)) = prs::teammate(conn, key) {
        return Some(json!({"kind": "teammate", "tone": "",
            "text": format!("PR #{} by {author}", pr.number), "href": format!("#{}/{}", pr.repo, pr.number)}));
    }
    let found = branches::kept_for(conn, key);
    let first = found.first()?;
    let branch = first
        .split_once(": ")
        .map_or(first.as_str(), |(_, branch)| branch);
    Some(
        json!({"kind": "branch", "tone": "", "text": format!("Branch {branch} on origin"),
        "title": found.join(" · ")}),
    )
}
