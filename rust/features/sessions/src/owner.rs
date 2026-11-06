//! Who holds a PR's ticket: a claim (`prw claim-ticket`), or a session of yours that is on it while it runs. PR Watch
//! starts no rebase, conflict session, check session or fix session on a held ticket's PRs. A session of yours is on
//! the ticket when its name carries the ticket's key, its story's key or its story's title number (the ticket board names its
//! sessions so: "ORD-028-orders"), or when it works in a clone of a watched repo whose checked-out
//! branch is the PR's own or carries the key. It is found as it runs: when it ends, the hold is gone, with nothing
//! to clear.
use std::path::Path;

use prw_core::claimed;
use prw_core::store::Connection;

use crate::listed::{self, Listed};
use crate::record;
use crate::yours::{git, repo_of};

/// True when `key` stands in `text` as a word of its own: "API-5121" is in "API-5121 void flag", not in "API-51213".
fn names(text: &str, key: &str) -> bool {
    if key.is_empty() {
        return false;
    }
    let (text, key) = (text.to_ascii_uppercase(), key.to_ascii_uppercase());
    let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    text.match_indices(&key).any(|(at, found)| {
        !word(text[..at].chars().next_back()) && !word(text[at + found.len()..].chars().next())
    })
}

/// Whether this session of yours is on the PR of `repo` with this `branch` and these ticket `keys`.
fn on(state_dir: &Path, one: &Listed, (repo, branch): (&str, &str), keys: &[String]) -> bool {
    if keys.iter().any(|key| names(&one.name, key)) {
        return true;
    }
    let Some(there) = repo_of(state_dir, &one.folder) else {
        return false;
    };
    let at = git(&one.folder, &["symbolic-ref", "--short", "-q", "HEAD"]);
    !at.is_empty()
        && ((there.name == repo && at == branch) || keys.iter().any(|key| names(&at, key)))
}

/// The line saying whose a PR is when a claim or a session of yours holds its ticket, none when nobody does. `key` is
/// the PR's (`<repo>#<number>`); its `ticket` may be empty (a PR that names none), then only its branch can find the
/// session.
pub fn held(
    conn: &Connection,
    state_dir: &Path,
    (key, ticket, branch): (&str, &str, &str),
) -> Option<String> {
    if let Some(claim) = claimed::held(conn, ticket) {
        return Some(claim);
    }
    let repo = key.split_once('#').map_or(key, |(repo, _)| repo);
    let keys: Vec<String> = [
        Some(ticket.to_string()),
        claimed::story_of(conn, ticket),
        claimed::story_label(conn, ticket),
    ]
        .into_iter()
        .flatten()
        .filter(|key| !key.is_empty())
        .collect();
    let ours = record::all(conn).ok()?;
    let one = listed::yours(&ours)
        .into_iter()
        .find(|one| on(state_dir, one, (repo, branch), &keys))?;
    let name = if one.name.is_empty() {
        "an unnamed session"
    } else {
        &one.name
    };
    Some(format!(
        "{} is held by your session {name} in {}: PR Watch's session stops here",
        if ticket.is_empty() { key } else { ticket },
        one.folder
    ))
}
