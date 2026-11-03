//! The PRs of each ticket, from the pictures the check kept: yours that name the ticket, in repo and number order.
use std::collections::HashMap;

use prw_core::keep;
use prw_core::store::Connection;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;

/// One PR of a ticket.
#[derive(Clone, Debug)]
pub struct Pr {
    pub repo: String,
    pub number: String,
    pub merged: bool,
    pub closed: bool,
}

impl Pr {
    pub fn open(&self) -> bool {
        !self.merged && !self.closed
    }

    /// `<repo>#<number>`, the key the PR's state is kept under.
    pub fn key(&self) -> String {
        format!("{}#{}", self.repo, self.number)
    }
}

/// {ticket: its PRs}.
pub fn by_ticket(conn: &Connection) -> HashMap<String, Vec<Pr>> {
    let mut found: HashMap<String, Vec<Pr>> = HashMap::new();
    for key in keep::picture_keys(conn, PR).unwrap_or_default() {
        let Some(picture) = keep::picture(conn, PR, &key)
            .ok()
            .flatten()
            .and_then(|facts| serde_json::from_str::<Picture>(&facts).ok())
        else {
            continue;
        };
        if !picture.mine || picture.ticket.is_empty() {
            continue;
        }
        let (repo, number) = key.split_once('#').unwrap_or((&key, ""));
        found.entry(picture.ticket).or_default().push(Pr {
            repo: repo.into(),
            number: number.into(),
            merged: picture.merged,
            closed: picture.closed,
        });
    }
    for prs in found.values_mut() {
        prs.sort_by_key(|pr| (pr.repo.clone(), pr.number.parse::<u64>().unwrap_or(0)));
    }
    found
}

/// The one a row shows: the first that is open, else the first.
pub fn shown(prs: &[Pr]) -> Option<&Pr> {
    prs.iter().find(|pr| pr.open()).or(prs.first())
}

/// True when a PR of yours that names `key` exists in any state (open, merged or closed): the old app's `who.first`.
pub fn has_any(conn: &Connection, key: &str) -> bool {
    by_ticket(conn).get(key).is_some_and(|prs| !prs.is_empty())
}
