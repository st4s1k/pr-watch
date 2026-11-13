//! Export of a session: its Claude Code log (`projects/<folder>/<id>.jsonl`) as one readable Markdown file, in code (no
//! session, no tokens): the facts, then each turn: PR Watch's first prompt, your messages, Claude's answers, each command
//! with its description, and each tool result folded to its first lines. Saved to
//! `<state folder>/exports/<session>-<time>.md`; an earlier export is never overwritten.
use std::path::{Path, PathBuf};

use prw_core::clock;
use prw_core::statedir::StateDir;
use prw_core::when::when;
use serde_json::{json, Value};

use crate::Error;

/// A tool result shows its first lines; the rest is counted.
const RESULT_LINES: usize = 6;

struct Turn {
    who: &'static str,
    at: String,
    text: String,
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

/// The turns of a session's log, in order: "pr-watch" (its first prompt), "You", "Claude". A side chain and a meta entry
/// are left out; the entries Claude makes one after another (its words, its calls, their results) are one turn.
fn turns(log: &str) -> Vec<Turn> {
    let mut found: Vec<Turn> = Vec::new();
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
        let who =
            if kind == "assistant" || blocks.iter().all(|block| block["type"] == "tool_result") {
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
            _ => found.push(Turn {
                who,
                at: entry["timestamp"].as_str().unwrap_or("").to_string(),
                text,
            }),
        }
    }
    found
}

/// The whole export: a title, the facts (`label: value`, none for an empty value), then each turn with its time as `now`
/// would say it.
fn markdown(log: &str, title: &str, facts: &[(&str, String)], now: i64) -> String {
    let mut lines = vec![format!("# {title}"), String::new()];
    lines.extend(
        facts
            .iter()
            .filter(|(_, value)| !value.is_empty())
            .map(|(label, value)| format!("- **{label}:** {value}")),
    );
    lines.push(String::new());
    for turn in turns(log) {
        let said = clock::parse_ms(&turn.at)
            .map(|ms| format!(" · {}", when(ms.div_euclid(1000), now)))
            .unwrap_or_default();
        lines.extend([
            format!("## {}{said}", turn.who),
            String::new(),
            turn.text,
            String::new(),
        ]);
    }
    lines.join("\n")
}

/// `20261105-010000`: the local time as a file name has it.
fn file_stamp(now: i64) -> String {
    clock::stamp(now + clock::local_offset(now))
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == 'T')
        .collect::<String>()
        .replace('T', "-")
}

/// Writes the export of the log at `log` to `exports/<name>-<time>.md` of the state folder; its path.
pub fn export(
    state_dir: &StateDir,
    (name, log): (&str, &Path),
    (title, facts): (&str, &[(&str, String)]),
    now: i64,
) -> Result<PathBuf, Error> {
    let text = std::fs::read(log).map_err(|why| Error::File {
        path: log.to_path_buf(),
        why,
    })?;
    let text = markdown(&String::from_utf8_lossy(&text), title, facts, now);
    let folder = state_dir.join("exports");
    let file = folder.join(format!("{name}-{}.md", file_stamp(now)));
    let part = file.with_extension("md.tmp");
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(&part, text))
        .and_then(|()| std::fs::rename(&part, &file))
        .map_err(|why| Error::File {
            path: file.to_path_buf(),
            why,
        })?;
    Ok(file)
}
