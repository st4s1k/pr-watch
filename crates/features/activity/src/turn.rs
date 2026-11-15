//! The turns of a session's log: who said what, and when.

use serde_json::{json, Value};

/// A tool result shows its first lines; the rest is counted.
const RESULT_LINES: usize = 6;

pub struct Turn {
    pub who: &'static str,
    pub at: String,
    pub text: String,
}

impl Turn {
    /// The turns of a session's log, in order: "pr-watch" (its first prompt), "You", "Claude". A side chain and a meta entry
    /// are left out; the entries Claude makes one after another (its words, its calls, their results) are one turn.
    pub fn all(log: &str) -> Vec<Self> {
        let mut found: Vec<Self> = Vec::new();
        let mut prompted = false;
        for line in log.lines() {
            let Ok(entry) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let kind = entry["type"].as_str().unwrap_or("");
            if !matches!(kind, "user" | "assistant")
                || entry["isMeta"] == true
                || entry["isSidechain"] == true
            {
                continue;
            }
            let content = &entry["message"]["content"];
            let plain;
            let blocks: &[Value] = match content {
                Value::Array(list) => list,
                other => {
                    plain = [json!({"type": "text", "text": other.as_str().unwrap_or("")})];
                    &plain
                }
            };
            let parts = parts_of(blocks);
            if parts.is_empty() {
                continue;
            }
            // the results of Claude's own calls are Claude's
            let who = if kind == "assistant"
                || blocks.iter().all(|block| block["type"] == "tool_result")
            {
                "Claude"
            } else {
                let who = if prompted { "You" } else { "pr-watch" };
                prompted = true;
                who
            };
            let text = parts.join("\n\n");
            match found.last_mut() {
                Some(last) if last.who == "Claude" && who == "Claude" => {
                    last.text.push_str("\n\n");
                    last.text.push_str(&text);
                }
                _ => found.push(Self {
                    who,
                    at: entry["timestamp"].as_str().unwrap_or("").to_string(),
                    text,
                }),
            }
        }
        found
    }
}

/// A message's or a tool result's text: a string, or the text of its text blocks.
fn text_of(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter(|block| block["type"] == "text")
            .map(|block| block["text"].as_str().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// Text in a code fence longer than any run of backticks in it.
fn fenced(text: &str, info: &str) -> String {
    let mut fence = "```".to_string();
    while text.contains(&fence) {
        fence.push('`');
    }
    format!("{fence}{info}\n{text}\n{fence}")
}

fn folded(text: &str) -> String {
    if text.trim().is_empty() {
        return "_(no output)_".to_string();
    }
    let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
    let more = lines.len().saturating_sub(RESULT_LINES);
    let shown = fenced(&lines[..lines.len() - more].join("\n"), "");
    match more {
        0 => shown,
        1 => format!("{shown}\n\n_… 1 more line_"),
        many => format!("{shown}\n\n_… {many} more lines_"),
    }
}

/// One tool call: a command with its description, or the tool and what it was given.
fn tool_line(block: &Value) -> String {
    let given = &block["input"];
    let field = |key: &str| given[key].as_str().unwrap_or("");
    let name = block["name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .unwrap_or("a tool");
    if name == "Bash" {
        let said = field("description").trim();
        let note = if said.is_empty() {
            String::new()
        } else {
            format!(": {said}")
        };
        return format!("**Command**{note}\n\n{}", fenced(field("command"), "sh"));
    }
    let what = ["file_path", "pattern", "path", "skill", "description"]
        .iter()
        .map(|key| field(key))
        .find(|value| !value.is_empty())
        .unwrap_or("");
    if what.is_empty() {
        format!("**{name}**")
    } else {
        format!("**{name}** `{what}`")
    }
}

/// The paragraphs one log entry says: its text, its tool calls, its tool results folded.
fn parts_of(blocks: &[Value]) -> Vec<String> {
    let mut parts = Vec::new();
    for block in blocks {
        match block["type"].as_str().unwrap_or("") {
            "text" => {
                let text = block["text"].as_str().unwrap_or("").trim();
                if !text.is_empty() {
                    parts.push(text.to_string());
                }
            }
            "tool_use" => parts.push(tool_line(block)),
            "tool_result" => {
                let head = if block["is_error"] == true {
                    "**Result (error)**"
                } else {
                    "**Result**"
                };
                parts.push(format!("{head}\n\n{}", folded(&text_of(&block["content"]))));
            }
            _ => {}
        }
    }
    parts
}
