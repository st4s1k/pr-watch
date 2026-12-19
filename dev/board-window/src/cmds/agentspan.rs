use super::devhome::DevHome;
use crate::devchat::DevChat;
use crate::reader::buildcosts::usd_of_tokens;
use crate::whole::Whole;
use prw_core::cli::log::SessionLog;
use prw_core::cli::logentry::LogEntry;
use prw_core::cli::logwho::LogWho;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::Path;
use tracing::field::Empty;
use tracing::Span;

#[derive(Debug, Default, PartialEq)]
pub struct TokenSum {
    input: i64,
    output: i64,
    cache_read: i64,
    cache_write: i64,
    usd: Option<f64>,
    turns: u64,
    took_s: i64,
}

impl TokenSum {
    pub fn of(entries: &[LogEntry]) -> TokenSum {
        let mut sum = TokenSum::default();
        let mut seen = HashSet::new();
        let model = entries.iter().filter(|e| e.who == LogWho::Model);
        for tokens in model.filter_map(|e| e.tokens.as_ref()) {
            if !tokens.message_key.is_empty() && !seen.insert(&tokens.message_key) {
                continue;
            }
            sum.turns += 1;
            sum.input += Whole::of(tokens.input);
            sum.output += Whole::of(tokens.output);
            sum.cache_read += Whole::of(tokens.cache_read);
            sum.cache_write += Whole::of(tokens.cache_creation);
            if let Some(usd) = usd_of_tokens(tokens) {
                *sum.usd.get_or_insert(0.0) += usd;
            }
        }
        let mut times = entries.iter().filter_map(|e| e.at);
        if let Some(first) = times.next() {
            sum.took_s = times.next_back().unwrap_or(first) - first;
        }
        sum
    }

    pub(crate) fn after<'a>(
        entries: &'a [LogEntry],
        last_key: Option<&str>,
    ) -> (&'a [LogEntry], bool) {
        if let Some(key) = last_key.filter(|k| !k.is_empty()) {
            if let Some(at) = entries
                .iter()
                .rposition(|e| e.tokens.as_ref().is_some_and(|t| t.message_key == key))
            {
                return (&entries[at + 1..], true);
            }
        }
        (entries, false)
    }

    pub(crate) fn last_message_key(entries: &[LogEntry]) -> Option<String> {
        entries
            .iter()
            .rev()
            .filter_map(|e| e.tokens.as_ref())
            .map(|t| t.message_key.as_str())
            .find(|k| !k.is_empty())
            .map(str::to_string)
    }

    pub(crate) fn record(&self, span: &Span) {
        span.record("turns", self.turns);
        span.record("tokens_in", self.input);
        span.record("tokens_out", self.output);
        span.record("cache_read", self.cache_read);
        span.record("cache_write", self.cache_write);
        span.record(
            "tokens",
            self.input + self.output + self.cache_read + self.cache_write,
        );
        if let Some(usd) = self.usd {
            span.record("usd", (usd * 1e4).round() / 1e4);
        }
        span.record("took_s", self.took_s);
    }
}

pub struct AgentSpan;

impl AgentSpan {
    pub fn transcript_of(hook: &Value) -> Option<String> {
        if let Some(own) = hook["agent_transcript_path"].as_str() {
            return Some(own.to_string());
        }
        let session = DevChat::transcript_path(hook)?;
        let agent = hook["agent_id"].as_str()?;
        Some(format!(
            "{}/subagents/agent-{agent}.jsonl",
            session.strip_suffix(".jsonl")?
        ))
    }

    fn state_key(hook: &Value) -> Option<String> {
        let sid = DevChat::session_id(hook)?;
        let agent_id = hook["agent_id"].as_str()?;
        Some(format!("{}:{agent_id}", sid.as_str()))
    }

    pub fn write_after(hook: &Value, transcript: &str, last_key: Option<&str>) -> Option<String> {
        let entries = SessionLog::parse_any(transcript);
        let (delta, matched) = TokenSum::after(&entries, last_key);
        let new_key = TokenSum::last_message_key(delta).or_else(|| last_key.map(str::to_string));
        let sum = TokenSum::of(delta);
        if matched && sum.turns == 0 {
            return new_key;
        }
        let span = tracing::info_span!(
            "agent",
            sid = Empty,
            agent_type = Empty,
            agent_id = Empty,
            turns = Empty,
            tokens_in = Empty,
            tokens_out = Empty,
            cache_read = Empty,
            cache_write = Empty,
            tokens = Empty,
            usd = Empty,
            took_s = Empty,
        );
        if let Some(sid) = DevChat::session_id(hook) {
            span.record("sid", sid.as_str());
        }
        for key in ["agent_type", "agent_id"] {
            if let Some(value) = hook[key].as_str() {
                span.record(key, value);
            }
        }
        sum.record(&span);
        new_key
    }

    pub fn write_at(hook: &Value, transcript: &str, state_dir: &Path) {
        let key = Self::state_key(hook);
        let file = state_dir.join("agent-last.json");
        let mut seen: BTreeMap<String, String> = fs::read_to_string(&file)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let last_key = key.as_deref().and_then(|k| seen.get(k)).map(String::as_str);
        let new_key = Self::write_after(hook, transcript, last_key);
        if let (Some(k), Some(mk)) = (key, new_key) {
            if seen.get(&k).map(String::as_str) != Some(mk.as_str()) {
                seen.insert(k, mk);
                if let Some(dir) = file.parent() {
                    let _ = fs::create_dir_all(dir);
                }
                if let Ok(text) = serde_json::to_string(&seen) {
                    let _ = fs::write(&file, text);
                }
            }
        }
    }

    pub fn write(hook: &Value, transcript: &str) {
        Self::write_after(hook, transcript, None);
    }

    pub fn main() -> i32 {
        let mut text = String::new();
        let _ = std::io::stdin().read_to_string(&mut text);
        let Ok(hook) = serde_json::from_str::<Value>(&text) else {
            return 0;
        };
        if !DevChat::is(&hook) {
            return 0;
        }
        if let Some(transcript) =
            Self::transcript_of(&hook).and_then(|path| fs::read_to_string(path).ok())
        {
            Self::write_at(&hook, &transcript, &DevHome::mac().join("state"));
        }
        0
    }
}
