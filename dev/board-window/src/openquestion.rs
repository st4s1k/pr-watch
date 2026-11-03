// The dev chat's Stop hook (`dev-open-question`): a reply that ends with a choice for the maintainer and made no
// AskUserQuestion call goes back once, to ask it as a quiz (the maintainer, 2026-10-24: "if you need decisions give me
// a quiz"; 2026-11-01: "Lessons become checks"). Passes in mode remote (no quizzes while they drive), for a question
// with no choice in it ("What's next?"), and on a second stop in the same turn (stop_hook_active), so it never loops.
use serde_json::Value;
use std::fs;

pub const REASON: &str = "open-question: your reply ends with a choice and no quiz. An open choice goes in AskUserQuestion, never in prose. Ask it as a quiz.";

/// The reason to send the reply back, or None to let it end. `remote`: the maintainer is driving, no quizzes.
pub fn block(hook: &Value, transcript: &str, remote: bool) -> Option<String> {
    if remote || hook["stop_hook_active"].as_bool().unwrap_or(false) {
        return None;
    }
    let (last, asked) = turn(transcript);
    let last = hook["last_assistant_message"].as_str().map(String::from).unwrap_or(last);
    (!asked && is_choice(&last)).then(|| REASON.to_string())
}

/// A last line that ends with "?" and does not open with what, why, how, when, where or who: a yes or no, or an either/or
pub fn is_choice(text: &str) -> bool {
    let line = text.trim().lines().last().unwrap_or("").trim().trim_end_matches(['*', '_', '`', ' ']);
    let first = line.trim_start_matches(['*', '_', '`', '-', '>', ' ']).split_whitespace().next().unwrap_or("");
    let first = first.split(['\'', '’']).next().unwrap_or("").trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    line.ends_with('?') && !["what", "why", "how", "when", "where", "who"].contains(&first.as_str())
}

/// The turn's last assistant text, and whether the turn (since the last real user message) called AskUserQuestion
fn turn(transcript: &str) -> (String, bool) {
    let (mut last, mut asked) = (String::new(), false);
    for line in transcript.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        let blocks = line["message"]["content"].as_array().cloned().unwrap_or_default();
        match line["type"].as_str() {
            Some("user") if !blocks.iter().any(|b| b["type"] == "tool_result") => (last, asked) = (String::new(), false),
            Some("assistant") => {
                for b in &blocks {
                    if b["type"] == "tool_use" && b["name"] == "AskUserQuestion" {
                        asked = true;
                    }
                    if b["type"] == "text" {
                        last = b["text"].as_str().unwrap_or("").to_string();
                    }
                }
            }
            _ => {}
        }
    }
    (last, asked)
}

/// Mode remote is on in ~/.pr-watch/dev-mode.json (.claude/skills/mode)
pub fn remote_mode() -> bool {
    let path = std::env::var("HOME").map(|h| format!("{h}/.pr-watch/dev-mode.json")).unwrap_or_default();
    let mode = fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    mode.is_some_and(|m| m["mode"] == "remote")
}
