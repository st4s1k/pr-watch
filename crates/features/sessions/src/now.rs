use prw_action::action::Word;
use prw_core::cli::hookpayload::HookPayload;
use prw_core::cli::log::SessionLog;
use prw_core::cli::logwho::LogWho;
use prw_core::cli::Cli;

use crate::record::Record;

pub const SAY: &str = "Say what you wait for before you stop: ticket-workflow now <KEY or repo pr> \"<what you do>\" --waits \"<what>\" --on \"<who>\". A run of yours is still going, and PR Watch shows your line on the card.";

pub struct Transcript<'a> {
    cli: Cli,
    path: &'a str,
}

impl<'a> Transcript<'a> {
    pub fn at(path: &'a str) -> Self {
        Self::for_cli(Cli::Claude, path)
    }

    pub fn for_cli(cli: Cli, path: &'a str) -> Self {
        Self { cli, path }
    }

    fn latest_turn(&self) -> Option<(Option<i64>, bool)> {
        let entries = SessionLog::at(self.cli, self.path).entries();
        if entries.is_empty() {
            return None;
        }
        let (mut began, mut background) = (None, false);
        for entry in entries {
            match entry.who {
                LogWho::User => (began, background) = (entry.at.or(began), false),
                LogWho::Model => {
                    background = background || entry.calls.iter().any(|call| call.background);
                }
                LogWho::Result | LogWho::Other => {}
            }
        }
        Some((began, background))
    }

    pub fn last_answer(&self) -> Option<String> {
        SessionLog::at(self.cli, self.path).last_answer()
    }

    pub fn latest_thinking(&self) -> Option<String> {
        let entries = SessionLog::at(self.cli, self.path).tail_entries(256 * 1024)?;
        let start = entries
            .iter()
            .rposition(|entry| entry.who == LogWho::User)
            .map_or(0, |at| at + 1);
        entries[start..]
            .iter()
            .rev()
            .filter(|entry| entry.who == LogWho::Model)
            .flat_map(|entry| entry.thoughts.iter().rev())
            .map(|text| crate::event::Event::one_line(text))
            .find(|text| !text.is_empty())
    }

    pub fn runs_in_background(&self, since: i64) -> bool {
        self.latest_turn()
            .is_some_and(|(began, background)| background && began.is_none_or(|at| at >= since))
    }

    pub fn owed(session: &Record, payload: &HookPayload) -> &'static str {
        if !prw_guard::has_word(session.kind, Word::Now) {
            return "";
        }
        let Some(path) = payload.transcript_path.as_deref() else {
            return "";
        };
        if payload.stop_active {
            return "";
        }
        match Transcript::for_cli(session.cli, path).latest_turn() {
            Some((began, true))
                if session.line.at == 0 || began.is_some_and(|began| session.line.at < began) =>
            {
                SAY
            }
            _ => "",
        }
    }
}
