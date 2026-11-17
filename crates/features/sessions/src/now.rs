//! The Stop hook's check of the line a session keeps about itself (`prw now`, fix/src/report.rs): a turn that ends with a run in the background and no line set since the turn began is
//! sent back once, to say what it waits for. A hook that cannot read the transcript lets the turn end.
use std::fs;

use prw_core::action::Word;
use prw_core::clock;
use serde_json::Value;

use crate::record::Record;

/// What a turn that ends with a run going and no line is told.
pub const SAY: &str = "Say what you wait for before you stop: prw now <KEY or repo pr> \"<what you do>\" --waits \"<what>\" --on \"<who>\". A run of yours is still going, and PR Watch shows your line on the card.";

/// One session's transcript: the file the Claude of the session writes its turns to.
pub struct Transcript<'a>(&'a str);

impl<'a> Transcript<'a> {
    pub(crate) fn time(text: &Value) -> Option<i64> {
        let whole = text.as_str()?.split('.').next()?.trim_end_matches('Z');
        // the transcript writes fractions of a second ("13:00:00.250Z"); the clock reads whole ones
        clock::parse(&format!("{whole}Z"))
    }

    pub fn at(path: &'a str) -> Self {
        Self(path)
    }

    /// What the transcript says of the latest turn: when it began, and whether it started a run in the background.
    /// None when the file does not read.
    fn latest_turn(&self) -> Option<(Option<i64>, bool)> {
        let (mut began, mut background) = (None, false);
        for entry in fs::read_to_string(self.0)
            .ok()?
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        {
            let content = &entry["message"]["content"];
            let results = content.as_array().is_some_and(|blocks| {
                !blocks.is_empty() && blocks.iter().all(|block| block["type"] == "tool_result")
            });
            if entry["type"] == "user" && !results {
                (began, background) = (Self::time(&entry["timestamp"]).or(began), false);
            } else if entry["type"] == "assistant" {
                background = background
                    || content.as_array().is_some_and(|blocks| {
                        blocks.iter().any(|b| {
                            b["type"] == "tool_use" && b["input"]["run_in_background"] == true
                        })
                    });
            }
        }
        Some((began, background))
    }

    /// Whether the latest turn of the transcript, if it began at or after `since`, started a run in the background: the
    /// session waits for it, and its result comes back as a message. A turn of an earlier start (a build resuming its
    /// plan's conversation) holds nothing. False when the file does not read.
    pub fn runs_in_background(&self, since: i64) -> bool {
        self.latest_turn()
            .is_some_and(|(began, background)| background && began.is_none_or(|at| at >= since))
    }

    /// SAY when the session ends a turn with a run going and no line set since the turn began, and was not sent back
    /// already; empty otherwise, and always for a kind whose table has no `now` (its guard would refuse the word).
    pub fn owed(session: &Record, hook: &Value) -> &'static str {
        if !prw_guard::has_word(session.kind, Word::Now) {
            return "";
        }
        let Some(path) = hook["transcript_path"].as_str() else {
            return "";
        };
        if hook["stop_hook_active"] == true {
            return "";
        }
        match Transcript::at(path).latest_turn() {
            Some((began, true))
                if session.line.at == 0 || began.is_some_and(|began| session.line.at < began) =>
            {
                SAY
            }
            _ => "",
        }
    }
}
