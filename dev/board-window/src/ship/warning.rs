use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

const NO_FILE: &str = "(no file)";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Warning {
    pub file: String,
    pub lint: String,
    pub line: u64,
    pub column: u64,
}

impl Warning {
    pub fn all(output: &str) -> BTreeSet<Warning> {
        output
            .lines()
            .filter_map(Self::message)
            .filter_map(|message| Self::of(&message))
            .collect()
    }

    pub fn message(line: &str) -> Option<Value> {
        let mut said: Value = serde_json::from_str(line).ok()?;
        (said["reason"] == "compiler-message").then(|| said["message"].take())
    }

    fn of(message: &Value) -> Option<Warning> {
        if message["level"] != "warning" {
            return None;
        }
        let code = message["code"]["code"].as_str();
        let primary = message["spans"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|span| span["is_primary"] == true);
        let Some(span) = primary else {
            return Some(Warning {
                file: NO_FILE.to_string(),
                lint: code?.to_string(),
                line: 0,
                column: 0,
            });
        };
        let file = span["file_name"].as_str()?;
        if Path::new(file).is_absolute() {
            return None;
        }
        Some(Warning {
            file: file.to_string(),
            lint: code.or_else(|| message["message"].as_str())?.to_string(),
            line: span["line_start"].as_u64()?,
            column: span["column_start"].as_u64()?,
        })
    }
}
