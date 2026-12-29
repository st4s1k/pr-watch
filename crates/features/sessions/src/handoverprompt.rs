use std::path::Path;

use prw_core::cli::log::SessionLog;
use prw_core::cli::logentry::LogEntry;
use prw_core::cli::logwho::LogWho;

use crate::record::Record;

const TURNS: usize = 6;
const TURN_CHARS: usize = 600;

pub(crate) struct HandoverPrompt;

impl HandoverPrompt {
    pub(crate) fn prompt(record: &Record) -> String {
        let entries = Self::entries_of(record);
        Self::prompt_from_entries(record, &entries)
    }

    pub(crate) fn move_prompt(prior: &Record, note: &str) -> String {
        let entries = Self::entries_of(prior);
        let lead = format!(
            "Continue the work of session {} in its new repo folder. Do not redo finished steps.",
            prior.id
        );
        let mut out = Self::build_prompt(prior, &entries, &lead);
        if !note.trim().is_empty() {
            out.push('\n');
            out.push_str(note.trim());
        }
        out
    }

    fn entries_of(record: &Record) -> Vec<LogEntry> {
        record
            .conversation
            .as_ref()
            .and_then(|id| SessionLog::of(record.cli, Path::new(&record.folder), id))
            .map_or_else(Vec::new, |log| log.entries())
    }

    pub(crate) fn resume_prompt(prior: &Record, input: &str) -> String {
        let mut prompt = Self::prompt(prior);
        if !input.trim().is_empty() {
            prompt.push('\n');
            prompt.push_str(input.trim());
        }
        prompt
    }

    fn original_task<'a>(record: &'a Record, entries: &'a [LogEntry]) -> Option<&'a str> {
        let first = record.first.trim();
        if !first.is_empty() {
            return Some(first);
        }
        let user_entries: Vec<_> = entries
            .iter()
            .filter(|entry| {
                entry.who == LogWho::User
                    && !entry.meta
                    && !entry.sidechain
                    && !entry.text.trim().is_empty()
            })
            .collect();
        let has_at = user_entries.iter().any(|entry| entry.at.is_some());
        let picked = if has_at {
            user_entries
                .iter()
                .find(|entry| entry.at.is_some_and(|at| at >= record.since))
        } else {
            user_entries.first()
        };
        picked.map(|entry| entry.text.trim())
    }

    pub(crate) fn prompt_from_entries(record: &Record, entries: &[LogEntry]) -> String {
        let lead = format!(
            "Continue the work of session {} (which reached {}'s usage limit). Keep its folder and branch; do not redo finished steps.",
            record.id,
            record.cli.name()
        );
        Self::build_prompt(record, entries, &lead)
    }

    fn build_prompt(record: &Record, entries: &[LogEntry], lead: &str) -> String {
        let mut out = format!("{lead}\n");
        if let Some(task) = Self::original_task(record, entries) {
            out.push_str("\nOriginal task:\n");
            out.push_str(task);
            out.push('\n');
        }
        let doing = if record.line.doing.is_empty() {
            record.now.as_str()
        } else {
            record.line.doing.as_str()
        };
        if !doing.trim().is_empty() {
            out.push_str("\nLast progress: ");
            out.push_str(doing.trim());
            out.push('\n');
        }
        let turns: Vec<(&str, String)> = entries
            .iter()
            .filter_map(|entry| {
                let who = match entry.who {
                    LogWho::User => "User",
                    LogWho::Model => "Assistant",
                    LogWho::Result | LogWho::Other => return None,
                };
                let text = entry.text.trim();
                (!text.is_empty())
                    .then(|| (who, prw_types::outside::Outside::cut(text, TURN_CHARS)))
            })
            .collect();
        let start = turns.len().saturating_sub(TURNS);
        if !turns[start..].is_empty() {
            out.push_str("\nRecent turns:\n");
            for (who, text) in &turns[start..] {
                out.push_str(who);
                out.push_str(": ");
                out.push_str(text);
                out.push('\n');
            }
        }
        out
    }
}
