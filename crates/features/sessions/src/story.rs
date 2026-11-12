//! A ticket's own session sees its PRs' state in a status line at the bottom of its window and under every message it
//! gets, written by code, never by a Claude turn. Each check writes `<ticket folder>/prs-status.txt` (tickets'
//! `storyline`); the session's launch settings name `prw event <id> status` and a prompt hook `prw event <id> prompt`,
//! which print it. A session of no ticket, or a ticket with no file, gets nothing added.
use prw_core::statedir::StateDir;
use std::path::PathBuf;

use crate::record::Record;

/// The heading of the lines under a message.
pub const HEAD: &str = "Your story's PRs now:";
const FILE: &str = "prs-status.txt";

/// The file of the ticket `key` (`<KEY>` or `<KEY>@<repo>`).
pub fn file(state_dir: &StateDir, key: &str) -> PathBuf {
    state_dir.ticket_work(key).join(FILE)
}

/// The lines of the file as they are now, "" when it has none.
pub fn lines(state_dir: &StateDir, key: &str) -> String {
    if key.is_empty() {
        return String::new();
    }
    std::fs::read_to_string(file(state_dir, key))
        .map(|text| text.trim().to_string())
        .unwrap_or_default()
}

/// The heading and the lines of the session's ticket, "" for none.
pub fn block(state_dir: &StateDir, session: &Record) -> String {
    match lines(state_dir, &session.key) {
        shown if shown.is_empty() => shown,
        shown => format!("{HEAD}\n{shown}"),
    }
}

/// `text` with the session's ticket's PRs' state under it, as it is now.
pub fn added(state_dir: &StateDir, session: &Record, text: &str) -> String {
    match block(state_dir, session) {
        shown if shown.is_empty() => text.to_string(),
        shown => format!("{text}\n\n{shown}"),
    }
}
