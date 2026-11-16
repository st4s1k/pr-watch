// The dev chat's Stop hook (`dev-open-question`): a reply that ends with a choice for the maintainer and made no
// AskUserQuestion call goes back once, to ask it as a quiz (the maintainer, 2026-10-24: "if you need decisions give me
// a quiz"; 2026-11-01: "Lessons become checks"). Passes in mode away (no quizzes while they are away: away.rs), for a question
// with no choice in it ("What's next?"), and on a second stop in the same turn (stop_hook_active), so it never loops.
// The same stop sends a reply back once when a markdown link names a file by a relative path: the maintainer clicks only
// `file:///` links (2026-11-16: "Topic file: [dev/topics/board-latency.md](dev/topics/board-latency.md)"), also in mode away.
use regex::Regex;
use serde_json::Value;

pub const REASON: &str = "open-question: your reply ends with a choice and no quiz. An open choice goes in AskUserQuestion, never in prose. Ask it as a quiz.";

pub const LINK_REASON: &str = "relative-link: write file:///Users/... for every file you name";

/// The dev chat's Stop hook that sends a reply back when it ends with a choice and no quiz, or links a file by a relative path
pub struct OpenQuestion;

impl OpenQuestion {
    /// The reason to send the reply back, or None to let it end. `away`: the maintainer is away, no quizzes.
    pub fn block(hook: &Value, transcript: &str, away: bool) -> Option<String> {
        if hook["stop_hook_active"].as_bool().unwrap_or(false) {
            return None;
        }
        let (last, asked) = turn(transcript);
        let last = hook["last_assistant_message"].as_str().map(String::from).unwrap_or(last);
        if let Some(link) = Self::relative_link(&last) {
            return Some(format!("{LINK_REASON} ({link})"));
        }
        (!away && !asked && Self::is_choice(&last)).then(|| REASON.to_string())
    }

    /// The first markdown link `[text](target)` whose target is a local path not written `file:///`
    pub fn relative_link(text: &str) -> Option<String> {
        let link = Regex::new(r"\[[^\]]*\]\(([^)\s]+)[^)]*\)").expect("pattern");
        let scheme = Regex::new(r"^(https?|mailto):|^#|^file:///").expect("pattern");
        let found = link.captures_iter(text).map(|c| c[1].to_string()).find(|target| !scheme.is_match(target));
        found
    }

    /// A last line that ends with "?" and does not open with what, why, how, when, where or who: a yes or no, or an either/or
    pub fn is_choice(text: &str) -> bool {
        let line = text.trim().lines().last().unwrap_or("").trim().trim_end_matches(['*', '_', '`', ' ']);
        let first = line.trim_start_matches(['*', '_', '`', '-', '>', ' ']).split_whitespace().next().unwrap_or("");
        let first = first.split(['\'', '’']).next().unwrap_or("").trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        line.ends_with('?') && !["what", "why", "how", "when", "where", "who"].contains(&first.as_str())
    }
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
