use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use prw_core::clock;
use serde_json::Value;

use crate::now::Transcript;

const TAIL: u64 = 512 * 1024;
const REFUSAL: &str = "PR Watch's guard:";
const SHOWN: usize = 300;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Call {
    pub what: String,
    pub result: String,
    pub error: bool,
    pub refused: bool,
    pub at: i64,
}

impl Call {
    fn cut(text: &str) -> String {
        text.chars().take(SHOWN).collect()
    }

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

    pub fn calls_in(text: &str, count: usize, since: i64) -> Vec<Call> {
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
                            at: Transcript::time(&entry["timestamp"]).unwrap_or(0),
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
        let mut kept: Vec<Call> = made
            .into_iter()
            .map(|(_, call)| call)
            .filter(|call| call.at >= since)
            .collect();
        kept.drain(..kept.len().saturating_sub(count));
        kept
    }

    pub fn calls(path: &Path, count: usize, since: i64) -> Vec<Call> {
        let read = || -> Option<String> {
            let mut file = std::fs::File::open(path).ok()?;
            let end = file.metadata().ok()?.len();
            file.seek(SeekFrom::Start(end.saturating_sub(TAIL))).ok()?;
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).ok()?;
            Some(String::from_utf8_lossy(&bytes).into_owned())
        };
        read().map_or_else(Vec::new, |text| Call::calls_in(&text, count, since))
    }

    pub fn line(&self) -> String {
        let how = match (self.refused, self.error) {
            (true, _) => "refused",
            (false, true) => "error",
            (false, false) => "ok",
        };
        format!(
            "{} {} → {how}: {}",
            clock::local_time(self.at),
            self.what,
            self.result.replace('\n', " ")
        )
    }
}

#[cfg(test)]
#[path = "tests/tail.rs"]
mod tests;
