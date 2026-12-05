use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

const NO_FILE: &str = "(no file)";
const TEST_FOLDER: &str = "tests";
const ALLOWED_IN_TESTS: [&str; 2] = ["clippy::unwrap_used", "clippy::expect_used"];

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

    pub fn primary(message: &Value) -> Option<&Value> {
        message["spans"]
            .as_array()?
            .iter()
            .find(|span| span["is_primary"] == true)
    }

    pub fn allowed(file: &str, lint: &str) -> bool {
        ALLOWED_IN_TESTS.contains(&lint)
            && Path::new(file)
                .components()
                .any(|part| part.as_os_str() == TEST_FOLDER)
    }

    fn callsite(mut span: &Value) -> Option<&Value> {
        while Path::new(span["file_name"].as_str()?).is_absolute() {
            let outer = &span["expansion"]["span"];
            if !outer.is_object() {
                break;
            }
            span = outer;
        }
        Some(span)
    }

    fn of(message: &Value) -> Option<Warning> {
        if message["level"] != "warning" {
            return None;
        }
        let code = message["code"]["code"].as_str();
        let Some(span) = Self::primary(message) else {
            return Some(Warning {
                file: NO_FILE.to_string(),
                lint: code?.to_string(),
                line: 0,
                column: 0,
            });
        };
        let span = Self::callsite(span)?;
        let file = span["file_name"].as_str()?;
        let lint = code.or_else(|| message["message"].as_str())?;
        if Path::new(file).is_absolute() || Self::allowed(file, lint) {
            return None;
        }
        Some(Warning {
            file: file.to_string(),
            lint: lint.to_string(),
            line: span["line_start"].as_u64()?,
            column: span["column_start"].as_u64()?,
        })
    }
}
