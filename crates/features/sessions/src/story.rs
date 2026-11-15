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

/// The status lines of a ticket's PRs, under one state folder.
pub struct StoryLine<'a> {
    state_dir: &'a StateDir,
}

impl<'a> StoryLine<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    /// The file of the ticket `key` (`<KEY>` or `<KEY>@<repo>`).
    pub fn file(&self, key: &str) -> PathBuf {
        self.state_dir.ticket_work(key).join(FILE)
    }

    /// The lines of the file as they are now, "" when it has none.
    pub fn lines(&self, key: &str) -> String {
        if key.is_empty() {
            return String::new();
        }
        std::fs::read_to_string(self.file(key))
            .map(|text| text.trim().to_string())
            .unwrap_or_default()
    }

    /// The heading and the lines of the session's ticket, "" for none.
    pub fn block(&self, session: &Record) -> String {
        match self.lines(&session.key) {
            shown if shown.is_empty() => shown,
            shown => format!("{HEAD}\n{shown}"),
        }
    }

    /// `text` with the session's ticket's PRs' state under it, as it is now.
    pub fn added(&self, session: &Record, text: &str) -> String {
        match self.block(session) {
            shown if shown.is_empty() => text.to_string(),
            shown => format!("{text}\n\n{shown}"),
        }
    }
}
