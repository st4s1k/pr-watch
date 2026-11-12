//! Who holds a PR's ticket: a claim (`prw claim-ticket`), or a session of yours that is on it while it runs. PR Watch
//! starts no rebase, conflict session, check session or fix session on a held ticket's PRs. A session of yours is on
//! the ticket when its name carries the ticket's key, its story's key or its story's title number (the ticket board names its
//! sessions so: "ORD-028-orders"), or when it works in a clholder(conn, state_dir, pr).map(|one| called(&one).to_string()) of a watched repo whose checked-out
//! branch is the PR's own or carries the key. It is found as it runs: when it ends, the hold is gone, with nothing
//! to clear.
use std::path::Path;

use prw_core::claimed;
use prw_core::prkey::PrKey;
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

/// The session of yours that is on the PR, as it runs: its name never the claim's. `key` is the PR's
/// (`<repo>#<number>`); its `ticket` may be empty (a PR that names none), then only its branch can find the session.
fn found(
    conn: &Connection,
    state_dir: &Path,
    (key, ticket, branch): (&str, &str, &str),
) -> Option<Listed> {
    let repo = PrKey::repo_of(key).unwrap_or(key);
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
    listed::yours(&ours)
        .into_iter()
        .find(|one| on(state_dir, one, (repo, branch), &keys))
}

fn called(one: &Listed) -> &str {
    if one.name.is_empty() {
        "an unnamed session"
    } else {
        &one.name
    }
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
    let one = found(conn, state_dir, (key, ticket, branch))?;
    Some(format!(
        "{} is held by your session {} in {}: PR Watch's session stops here",
        if ticket.is_empty() { key } else { ticket },
        called(&one),
        one.folder
    ))
}

/// The name of the session of yours that holds the PR's ticket while it runs; none when no session of yours does.
/// The card names it as the owner of the PR's open work.
pub fn session(conn: &Connection, state_dir: &Path, pr: (&str, &str, &str)) -> Option<String> {
    found(conn, state_dir, pr).map(|one| called(&one).to_string())
}

/// The session of yours that holds the PR's ticket while it runs, under a claim too: PR Watch tells it what waits on
/// the PR. Its fix session may take the PR from it only when no claim holds the ticket (see `prw_fix::holder`).
pub fn holder(conn: &Connection, state_dir: &Path, pr: (&str, &str, &str)) -> Option<Listed> {
    found(conn, state_dir, pr)
}
