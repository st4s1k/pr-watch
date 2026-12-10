use super::agentspan::TokenSum;
use super::devhome::DevHome;
use crate::devchat::DevChat;
use prw_core::cli::{log::SessionLog, logentry::LogEntry, logwho::LogWho};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Read;
use std::path::Path;
use tracing::field::Empty;

pub struct ReplyCheck;

impl ReplyCheck {
    fn since_prompt(entries: &[LogEntry]) -> &[LogEntry] {
        let prompt = entries
            .iter()
            .rposition(|e| !e.meta && e.who == LogWho::User && !e.text.trim().is_empty());
        &entries[prompt.map_or(0, |at| at + 1)..]
    }

    fn text_of(reply: &[LogEntry]) -> &str {
        reply
            .iter()
            .rev()
            .find(|e| e.who == LogWho::Model && !e.text.trim().is_empty())
            .map_or("", |e| e.text.as_str())
    }

    pub fn last_reply(transcript: &str) -> String {
        let entries = SessionLog::parse_any(transcript);
        Self::text_of(Self::since_prompt(&entries)).to_string()
    }

    fn since_prompt_after<'a>(
        entries: &'a [LogEntry],
        last_key: Option<&str>,
    ) -> (&'a [LogEntry], bool) {
        let reply = Self::since_prompt(entries);
        if let Some(key) = last_key.filter(|k| !k.is_empty()) {
            if let Some(at) = reply
                .iter()
                .rposition(|e| e.tokens.as_ref().is_some_and(|t| t.message_key == key))
            {
                return (&reply[at + 1..], true);
            }
        }
        (reply, false)
    }

    fn last_message_key(entries: &[LogEntry]) -> Option<String> {
        entries
            .iter()
            .rev()
            .filter_map(|e| e.tokens.as_ref())
            .map(|t| t.message_key.as_str())
            .find(|k| !k.is_empty())
            .map(str::to_string)
    }

    pub fn checked_after(
        hook: &Value,
        transcript: &str,
        last_key: Option<&str>,
    ) -> (Vec<String>, Option<String>) {
        let entries = SessionLog::parse_any(transcript);
        let (reply, matched) = Self::since_prompt_after(&entries, last_key);
        let new_key = Self::last_message_key(reply).or_else(|| last_key.map(str::to_string));
        if matched && reply.is_empty() {
            return (Vec::new(), new_key);
        }
        let span = tracing::info_span!(
            "reply",
            sid = Empty,
            turns = Empty,
            tokens_in = Empty,
            tokens_out = Empty,
            cache_read = Empty,
            cache_write = Empty,
            tokens = Empty,
            usd = Empty,
            took_s = Empty,
            verdict = Empty,
        );
        if let Some(sid) = DevChat::session_id(hook) {
            span.record("sid", sid.as_str());
        }
        TokenSum::of(reply).record(&span);
        let bare = Self::bare_picks(Self::text_of(reply));
        let verdict = if bare.is_empty() {
            "pass".to_string()
        } else {
            format!("bare {}", bare.len())
        };
        span.record("verdict", verdict.as_str());
        (bare, new_key)
    }

    pub fn checked_at(hook: &Value, transcript: &str, state_dir: &Path) -> Vec<String> {
        let sid = DevChat::session_id(hook).map(|id| id.as_str().to_string());
        let file = state_dir.join("reply-last.json");
        let mut seen: BTreeMap<String, String> = fs::read_to_string(&file)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let last_key = sid
            .as_deref()
            .and_then(|id| seen.get(id))
            .map(String::as_str);
        let (bare, new_key) = Self::checked_after(hook, transcript, last_key);
        if let (Some(id), Some(key)) = (sid, new_key) {
            if seen.get(&id).map(String::as_str) != Some(key.as_str()) {
                seen.insert(id, key);
                if let Some(dir) = file.parent() {
                    let _ = fs::create_dir_all(dir);
                }
                if let Ok(text) = serde_json::to_string(&seen) {
                    let _ = fs::write(&file, text);
                }
            }
        }
        bare
    }

    pub fn checked(hook: &Value, transcript: &str) -> Vec<String> {
        Self::checked_after(hook, transcript, None).0
    }

    fn paragraphs(reply: &str) -> Vec<String> {
        let mut fenced = false;
        let mut lines: Vec<&str> = Vec::new();
        for line in reply.lines() {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
                lines.push("");
            } else {
                lines.push(if fenced { "" } else { line });
            }
        }
        lines
            .split(|l| l.trim().is_empty())
            .filter(|p| !p.is_empty())
            .map(|p| p.join(" "))
            .collect()
    }

    fn sentence(paragraph: &str, from: usize) -> String {
        let rest = paragraph[from..]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let end = rest
            .char_indices()
            .find(|&(i, c)| {
                ".!?".contains(c) && rest[i + 1..].chars().next().is_none_or(char::is_whitespace)
            })
            .map_or(rest.len(), |(i, _)| i + 1);
        rest[..end].chars().take(120).collect()
    }

    fn argued(paragraph: &str) -> bool {
        let lower = paragraph.to_lowercase();
        lower.contains("because") && lower.contains("downside")
    }

    pub fn bare_picks(reply: &str) -> Vec<String> {
        let paragraphs = Self::paragraphs(reply);
        let mut bare = Vec::new();
        for (i, paragraph) in paragraphs.iter().enumerate() {
            let lower = paragraph.to_ascii_lowercase();
            let Some(at) = lower
                .match_indices("my pick is")
                .map(|(at, _)| at)
                .find(|&at| !lower[..at].ends_with("downside of "))
            else {
                continue;
            };
            let both = format!(
                "{paragraph} {}",
                paragraphs.get(i + 1).map_or("", String::as_str)
            );
            if !Self::argued(paragraph) && !Self::argued(&both) {
                bare.push(Self::sentence(paragraph, at));
            }
        }
        bare
    }

    fn refusal(bare: &[String]) -> String {
        bare.iter()
            .fold(String::new(), |mut out, pick| {  let _ = writeln!(out, "A pick without its arguments: \"{pick}\". Say why it beats the other option (because …) and its cost (The downside of my pick is that …)."); out })
    }

    pub fn main() -> i32 {
        let mut text = String::new();
        let _ = std::io::stdin().read_to_string(&mut text);
        let Ok(hook) = serde_json::from_str::<Value>(&text) else {
            return 0;
        };
        if hook["stop_hook_active"] == true
            || hook["continuationActive"] == true
            || !DevChat::is(&hook)
        {
            return 0;
        }
        let Some(transcript) =
            DevChat::transcript_path(&hook).and_then(|p| fs::read_to_string(p).ok())
        else {
            return 0;
        };
        let bare = Self::checked_at(&hook, &transcript, &DevHome::mac().join("state"));
        if bare.is_empty() {
            return 0;
        }
        let reason = Self::refusal(&bare);
        if DevChat::is_agy(&hook) {
            println!(
                "{}",
                serde_json::json!({ "decision": "continue", "reason": reason.trim_end() })
            );
            return 0;
        }
        eprint!("{reason}");
        2
    }
}
