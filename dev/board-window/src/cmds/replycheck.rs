use serde_json::Value;
use std::fmt::Write as _;
use std::fs;
use std::io::Read;

pub struct ReplyCheck;

impl ReplyCheck {
    fn is_user_turn(record: &Value) -> bool {
        if record["type"] == "USER_INPUT" {
            return true;
        }
        if record["type"] != "user" || record["isMeta"] == true {
            return false;
        }
        match &record["message"]["content"] {
            Value::String(text) => !text.trim().is_empty(),
            Value::Array(blocks) => blocks.iter().any(|b| b["type"] == "text"),
            _ => false,
        }
    }

    pub fn last_reply(transcript: &str) -> String {
        let mut reply: Vec<String> = Vec::new();
        for record in transcript
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        {
            if Self::is_user_turn(&record) {
                reply.clear();
            } else if record["type"] == "assistant" {
                let blocks = record["message"]["content"]
                    .as_array()
                    .into_iter()
                    .flatten();
                let texts: Vec<String> = blocks
                    .filter(|b| b["type"] == "text")
                    .filter_map(|b| b["text"].as_str())
                    .map(String::from)
                    .collect();
                if !texts.is_empty() {
                    reply = texts;
                }
            } else if record["type"] == "PLANNER_RESPONSE" {
                if let Some(c) = record["content"].as_str().filter(|s| !s.trim().is_empty()) {
                    reply = vec![c.to_string()];
                }
            }
        }
        reply.join("\n\n")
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
            || !crate::devchat::DevChat::is(&hook)
        {
            return 0;
        }
        let Some(transcript) = crate::devchat::DevChat::transcript_path(&hook)
            .and_then(|p| fs::read_to_string(p).ok())
        else {
            return 0;
        };
        let bare = Self::bare_picks(&Self::last_reply(&transcript));
        if bare.is_empty() {
            return 0;
        }
        let reason = Self::refusal(&bare);
        if crate::devchat::DevChat::is_agy(&hook) {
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
