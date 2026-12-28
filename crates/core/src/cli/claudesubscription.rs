use serde_json::Value;

use super::limithit::LimitHit;
use super::logentry::LogEntry;
use super::logwho::LogWho;

pub(crate) struct ClaudeSubscription;

impl ClaudeSubscription {
    fn is_inactive_word(word: &str) -> bool {
        matches!(
            word,
            "canceled"
                | "cancelled"
                | "ended"
                | "expired"
                | "inactive"
                | "past_due"
                | "past due"
                | "unpaid"
                | "none"
        )
    }

    pub(crate) fn inactive(val: &Value) -> Option<String> {
        if val["subscriptionActive"] == false || val["hasActiveSubscription"] == false {
            return Some("Claude subscription is inactive".into());
        }
        if let Some(status) = val["subscriptionStatus"].as_str() {
            let low = status.trim().to_ascii_lowercase();
            if Self::is_inactive_word(&low) {
                return Some(format!("Claude subscription is {low}"));
            }
        }
        let auth = val["authMethod"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let api_auth = matches!(auth.as_str(), "api_key" | "apikey" | "bedrock" | "vertex");
        if !api_auth {
            if let Some(sub) = val["subscriptionType"].as_str() {
                let low = sub.trim().to_ascii_lowercase();
                if low == "free" || Self::is_inactive_word(&low) {
                    return Some("Claude subscription is inactive".into());
                }
            } else if auth == "claudeai" && val.get("subscriptionType") == Some(&Value::Null) {
                return Some("Claude subscription is inactive".into());
            }
        }
        None
    }

    fn clean_line(line: &str) -> String {
        let trimmed = line
            .trim()
            .trim_start_matches(['⎿', '●', '•', '✗', '⚠', '>', '❯'])
            .trim();
        let trimmed = trimmed
            .strip_prefix("Error:")
            .or_else(|| trimmed.strip_prefix("error:"))
            .unwrap_or(trimmed)
            .trim();
        trimmed.replace('’', "'")
    }

    fn is_refusal_line(line: &str) -> bool {
        let cleaned = Self::clean_line(line);
        let lower = cleaned.to_ascii_lowercase();
        lower.starts_with("claude code can't use your claude subscription")
            || lower.starts_with("claude code cannot use your claude subscription")
    }

    fn is_once_fixed(line: &str) -> bool {
        Self::clean_line(line)
            .to_ascii_lowercase()
            .starts_with("once fixed, send a message")
    }

    fn is_status_line(line: &str) -> bool {
        let lower = Self::clean_line(line).to_ascii_lowercase();
        (lower.starts_with("your claude subscription") || lower.starts_with("your subscription"))
            && (lower.contains("ended")
                || lower.contains("past due")
                || lower.contains("inactive")
                || lower.contains("expired")
                || lower.contains("canceled")
                || lower.contains("cancelled"))
    }

    pub(crate) fn refused_on_screen(lines: &[String]) -> Option<String> {
        let tail = LimitHit::screen_tail(lines);
        if let Some(hit) = tail.iter().find(|line| Self::is_refusal_line(line)) {
            return Some(Self::clean_line(hit));
        }
        if tail.iter().any(|line| Self::is_once_fixed(line)) {
            if let Some(hit) = tail.iter().find(|line| Self::is_status_line(line)) {
                return Some(Self::clean_line(hit));
            }
        }
        None
    }

    pub(crate) fn refused_in_log(entries: &[LogEntry]) -> Option<String> {
        for entry in entries.iter().rev() {
            if entry.who == LogWho::Other {
                continue;
            }
            if matches!(entry.who, LogWho::Result | LogWho::User) {
                return None;
            }
            if !entry.api_error && !entry.calls.is_empty() {
                return None;
            }
            for line in entry.text.lines() {
                if Self::is_refusal_line(line) {
                    return Some(Self::clean_line(line));
                }
            }
            if entry.api_error {
                let lower = entry.text.to_ascii_lowercase().replace('’', "'");
                if lower.contains("claude subscription")
                    && (lower.contains("can't use")
                        || lower.contains("cannot use")
                        || lower.contains("ended")
                        || lower.contains("inactive")
                        || lower.contains("past due"))
                {
                    return Some(entry.text.trim().to_string());
                }
            }
            return None;
        }
        None
    }
}
