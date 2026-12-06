use std::fmt::Write as _;
use std::path::Path;

use prw_core::cli::log::SessionLog;
use prw_core::cli::logwho::LogWho;

use crate::record::Record;

const SHOWN: usize = 800;
const DEFAULT_LAST: usize = 40;
const MOST: usize = 200;

pub struct History {
    name: String,
    log: Option<SessionLog>,
}

impl History {
    pub fn of(record: &Record) -> Self {
        Self {
            name: record.id.to_string(),
            log: record
                .conversation
                .as_ref()
                .and_then(|id| SessionLog::of(record.cli, Path::new(&record.folder), id)),
        }
    }

    pub fn read(&self, last: Option<usize>) -> String {
        let wanted = last.unwrap_or(DEFAULT_LAST).clamp(1, MOST);
        let Some(log) = &self.log else {
            return format!("No history is kept for {}.\n", self.name);
        };
        let all: Vec<(&str, String)> = log
            .entries()
            .into_iter()
            .filter_map(|entry| {
                let who = match entry.who {
                    LogWho::User => "prompt",
                    LogWho::Model => "answer",
                    LogWho::Result | LogWho::Other => return None,
                };
                let text = entry.text.trim();
                (!text.is_empty()).then(|| (who, text.chars().take(SHOWN).collect()))
            })
            .collect();
        let from = all.len().saturating_sub(wanted);
        all[from..]
            .iter()
            .fold(String::new(), |mut out, (who, text)| {
                let _ = writeln!(out, "{who}: {text}");
                out
            })
    }
}

#[cfg(test)]
#[path = "tests/history.rs"]
mod tests;
