use crate::devchat::DevChat;
use crate::reader::buildcosts::usd_of_tokens;
use crate::whole::Whole;
use prw_core::cli::log::SessionLog;
use prw_core::cli::logentry::LogEntry;
use prw_core::cli::logwho::LogWho;
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::io::Read;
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

    pub fn write(hook: &Value, transcript: &str) {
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
        TokenSum::of(&SessionLog::parse_any(transcript)).record(&span);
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
            Self::write(&hook, &transcript);
        }
        0
    }
}
