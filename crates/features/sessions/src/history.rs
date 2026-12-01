use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::record::Record;

const SHOWN: usize = 800;
const DEFAULT_LAST: usize = 40;
const MOST: usize = 200;

pub struct History {
    name: String,
    log: Option<PathBuf>,
}

impl History {
    pub fn of(record: &Record) -> Self {
        Self {
            name: record.id.clone(),
            log: prw_usage::units::log_of(&record.claude),
        }
    }

    fn texts(entry: &Value) -> Option<(&'static str, String)> {
        let who = match entry["type"].as_str()? {
            "user" => "prompt",
            "assistant" => "answer",
            _ => return None,
        };
        let content = &entry["message"]["content"];
        let text = match content {
            Value::String(text) => text.clone(),
            Value::Array(blocks) => blocks
                .iter()
                .filter(|block| block["type"] == "text")
                .filter_map(|block| block["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => return None,
        };
        let text = text.trim();
        (!text.is_empty()).then(|| (who, text.chars().take(SHOWN).collect()))
    }

    pub fn read(&self, last: Option<usize>) -> String {
        let wanted = last.unwrap_or(DEFAULT_LAST).clamp(1, MOST);
        let Some(path) = &self.log else {
            return format!("No history is kept for {}.\n", self.name);
        };
        let text = fs::read_to_string(path).unwrap_or_default();
        let all: Vec<(&str, String)> = text
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter_map(|entry| Self::texts(&entry))
            .collect();
        let from = all.len().saturating_sub(wanted);
        all[from..]
            .iter()
            .fold(String::new(), |mut out, (who, text)| {
                let _ = writeln!(out, "{who}: {text}");
                out
            })
    }
}

#[cfg(test)]
#[path = "tests/history.rs"]
mod tests;
