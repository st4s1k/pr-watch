use std::path::Path;

use prw_core::cli::log::SessionLog;
use prw_core::cli::logentry::LogEntry;
use prw_core::cli::logwho::LogWho;
use prw_core::cli::Cli;

use crate::doing::Call as DoingCall;
use crate::event::Event;
use crate::record::Record;

const TAIL: u64 = 256 * 1024;
const SAID_MAX: usize = 80;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Live {
    pub now: String,
    pub now_at: i64,
    pub said: String,
}

impl Live {
    pub fn of(record: &Record) -> Self {
        let Some(id) = record.conversation.as_ref() else {
            return Self::default();
        };
        let Some(log) = SessionLog::of(record.cli, Path::new(&record.folder), id) else {
            return Self::default();
        };
        Self::from_entries(&log.tail_entries(TAIL).unwrap_or_default(), record.began)
    }

    pub fn from_log(cli: Cli, text: &str, since: i64) -> Self {
        Self::from_entries(&SessionLog::parse(cli, text), since)
    }

    pub fn from_entries(entries: &[LogEntry], since: i64) -> Self {
        let mut now = String::new();
        let mut now_at = 0;
        let mut said = String::new();

        for entry in entries.iter().rev() {
            if let Some(at) = entry.at {
                if since > 0 && at < since {
                    continue;
                }
            }
            if now.is_empty() {
                for call in entry.calls.iter().rev() {
                    let described = call.shell_description().unwrap_or_default();
                    let raw = if described.is_empty() {
                        DoingCall::words_of(&call.name, &call.input)
                    } else {
                        described.to_string()
                    };
                    if !raw.is_empty() {
                        now = Event::one_line(&Self::shorten_paths(&raw));
                        now_at = entry.at.unwrap_or(0);
                        break;
                    }
                }
            }
            if said.is_empty() && entry.who == LogWho::Model && !entry.text.is_empty() {
                said = Event::cut(&Self::shorten_paths(&entry.text), SAID_MAX);
            }
            if !now.is_empty() && !said.is_empty() {
                break;
            }
        }

        Self { now, now_at, said }
    }

    pub fn shorten_paths(text: &str) -> String {
        text.split_whitespace()
            .map(Self::shorten_token)
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn shorten_token(token: &str) -> String {
        if token.contains("://") {
            return token.to_string();
        }
        let lead = token
            .find(|c: char| !matches!(c, '`' | '\'' | '"' | '(' | '[' | '{'))
            .unwrap_or(token.len());
        let tail_end = token
            .rfind(|c: char| !matches!(c, '`' | '\'' | '"' | ')' | ']' | '}' | ',' | ';' | '.'))
            .map_or(lead, |idx| {
                idx + token[idx..].chars().next().map_or(0, char::len_utf8)
            });
        if tail_end <= lead {
            return token.to_string();
        }
        let core = &token[lead..tail_end];
        let parts: Vec<&str> = core.split('/').filter(|part| !part.is_empty()).collect();
        if parts.len() < 3 {
            return token.to_string();
        }
        let kept = &parts[parts.len() - 2..];
        format!(
            "{}{}/{}{}",
            &token[..lead],
            kept[0],
            kept[1],
            &token[tail_end..]
        )
    }
}

#[cfg(test)]
#[path = "tests/live.rs"]
mod tests;
