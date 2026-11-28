use std::fs;

use prw_core::action::Word;
use prw_core::clock;
use serde_json::Value;

use crate::record::Record;

pub const SAY: &str = "Say what you wait for before you stop: prw now <KEY or repo pr> \"<what you do>\" --waits \"<what>\" --on \"<who>\". A run of yours is still going, and PR Watch shows your line on the card.";

pub struct Transcript<'a>(&'a str);

impl<'a> Transcript<'a> {
    pub(crate) fn time(text: &Value) -> Option<i64> {
        let whole = text.as_str()?.split('.').next()?.trim_end_matches('Z');
        clock::parse(&format!("{whole}Z"))
    }

    pub fn at(path: &'a str) -> Self {
        Self(path)
    }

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

    pub fn last_answer(&self) -> Option<String> {
        let written = fs::read_to_string(self.0).ok()?;
        let entry = written
            .lines()
            .rev()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|entry| entry["type"] == "assistant")?;
        let content = &entry["message"]["content"];
        Some(match content.as_array() {
            Some(blocks) => blocks
                .iter()
                .filter_map(|block| block["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            None => content.as_str()?.into(),
        })
    }

    pub fn runs_in_background(&self, since: i64) -> bool {
        self.latest_turn()
            .is_some_and(|(began, background)| background && began.is_none_or(|at| at >= since))
    }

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
