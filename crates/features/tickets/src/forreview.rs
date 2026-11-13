//! What a private review of your PR reads of its ticket: your instructions of the session that made it (bin/tickets/
//! rules.py is the reference) and the story's decisions (decisions.rs). Both are words in the review's start, read
//! only: the review reads them before any finding and never raises what they rule out.

use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::story::Story;

use crate::work::Work;
use crate::{decisions, instructions};

const RULES: &str = "ticket's rules: your user's rules for this ticket, read only; read them, and the skills they name, before any finding. A finding never asks for what they rule out (a title, a PR state, a layout they set)";

/// True when PR Watch's session worked on `ticket` (or on its story, building its subtasks) in `repo`.
fn made_in(conn: &Connection, ticket: &str, repo: &str) -> bool {
    [ticket.to_string(), Story::of(conn, ticket).key]
        .iter()
        .any(|key| Work::of(conn, key).is_some_and(|work| work.repo == repo))
}

/// The start lines of a private review of a PR of `ticket` in `repo`: your rules (only when PR Watch's session on the
/// ticket made the PR, in that repo, and you have rules for it), then the story's decisions. None without a ticket.
pub fn start_lines(
    state_dir: &StateDir,
    conn: &Connection,
    ticket: &str,
    repo: &str,
) -> Vec<String> {
    if ticket.is_empty() {
        return Vec::new();
    }
    let rules = if made_in(conn, ticket, repo) {
        instructions::for_review(state_dir, repo)
    } else {
        Vec::new()
    };
    let mut said = Vec::new();
    if !rules.is_empty() {
        said.push(format!("{RULES}:"));
        for rule in rules {
            said.extend(rule.trim().lines().map(|line| format!("  {line}")));
        }
    }
    said.extend(decisions::lines(conn, ticket));
    said
}
