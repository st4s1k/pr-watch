use prw_types::statedir::StateDir;
use prw_types::ticketkey::TicketKey;
use std::path::PathBuf;

use crate::record::Record;

pub const HEAD: &str = "Your story's PRs now:";
const FILE: &str = "prs-status.txt";

pub struct StoryLine<'a> {
    state_dir: &'a StateDir,
}

impl<'a> StoryLine<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub fn file(&self, key: &str) -> PathBuf {
        match TicketKey::parse_unit(key) {
            Ok((ticket, _)) => self.state_dir.ticket_work(&ticket).join(FILE),
            Err(_) => self
                .state_dir
                .join("tickets")
                .join(key.replace(['/', '\\'], "_"))
                .join(FILE),
        }
    }

    pub fn lines(&self, key: &str) -> String {
        if key.is_empty() {
            return String::new();
        }
        std::fs::read_to_string(self.file(key))
            .map(|text| text.trim().to_string())
            .unwrap_or_default()
    }

    pub fn block(&self, session: &Record) -> String {
        match self.lines(&session.key.to_string()) {
            shown if shown.is_empty() => shown,
            shown => format!("{HEAD}\n{shown}"),
        }
    }

    pub fn added(&self, session: &Record, text: &str) -> String {
        match self.block(session) {
            shown if shown.is_empty() => text.to_string(),
            shown => format!("{text}\n\n{shown}"),
        }
    }
}
