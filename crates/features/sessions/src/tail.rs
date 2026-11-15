//! The last tool calls of a session, read from the end of its transcript: what it called, what came back, whether
//! that was an error and whether PR Watch's guard refused it. The watch's signs read them (`signs`), and the judge
//! reads them with `prw watch log`.
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde_json::Value;

/// Bytes of a transcript read: the calls that count are at its end.
const TAIL: u64 = 512 * 1024;
/// What the guard writes in front of the line of a refusal.
const REFUSAL: &str = "PR Watch's guard:";
/// The longest `what` or `result` kept.
const SHOWN: usize = 300;

/// One call and what came back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Call {
    /// The tool and its input: `Bash {"command": ...}`.
    pub what: String,
    pub result: String,
    pub error: bool,
    /// An error that is the guard's refusal.
    pub refused: bool,
}

impl Call {
    fn cut(text: &str) -> String {
        text.chars().take(SHOWN).collect()
    }

    /// The text of a tool result: a string, or the `text` of each part.
    fn text_of(content: &Value) -> String {
        match content {
            Value::String(text) => text.clone(),
            Value::Array(parts) => parts
                .iter()
                .filter_map(|part| part["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => String::new(),
        }
    }

    /// The last `count` calls of the transcript `text`, oldest first; a call with no result yet has an empty one.
    pub fn calls_in(text: &str, count: usize) -> Vec<Call> {
        let mut made: Vec<(String, Call)> = Vec::new();
        for entry in text
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        {
            for part in entry["message"]["content"].as_array().into_iter().flatten() {
                let id = |name: &str| part[name].as_str().unwrap_or_default().to_string();
                if part["type"] == "tool_use" {
                    let what = format!("{} {}", part["name"].as_str().unwrap_or(""), part["input"]);
                    made.push((
                        id("id"),
                        Call {
                            what: Call::cut(&what),
                            ..Call::default()
                        },
                    ));
                } else if part["type"] == "tool_result" {
                    let wanted = id("tool_use_id");
                    if let Some((_, call)) = made.iter_mut().rev().find(|(id, _)| *id == wanted) {
                        let result = Call::text_of(&part["content"]);
                        call.error = part["is_error"] == true;
                        call.refused = call.error && result.contains(REFUSAL);
                        call.result = Call::cut(&result);
                    }
                }
            }
        }
        let skip = made.len().saturating_sub(count);
        made.into_iter().skip(skip).map(|(_, call)| call).collect()
    }

    /// The last `count` calls of the transcript file at `path`; none when it does not read.
    pub fn calls(path: &Path, count: usize) -> Vec<Call> {
        let read = || -> Option<String> {
            let mut file = std::fs::File::open(path).ok()?;
            let end = file.metadata().ok()?.len();
            file.seek(SeekFrom::Start(end.saturating_sub(TAIL))).ok()?;
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).ok()?;
            Some(String::from_utf8_lossy(&bytes).into_owned())
        };
        read().map_or_else(Vec::new, |text| Call::calls_in(&text, count))
    }

    /// One call as a line of `prw watch log`.
    pub fn line(&self) -> String {
        let how = match (self.refused, self.error) {
            (true, _) => "refused",
            (false, true) => "error",
            (false, false) => "ok",
        };
        format!("{} → {how}: {}", self.what, self.result.replace('\n', " "))
    }
}

#[cfg(test)]
#[path = "tests/tail.rs"]
mod tests;
