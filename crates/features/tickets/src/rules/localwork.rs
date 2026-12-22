use serde_json::{json, Value};

use crate::LocalWorkError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Fail,
    Yours,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub what: String,
    pub outcome: Outcome,
    pub why: String,
}

impl Part {
    pub fn of(one: &Value) -> Result<Part, LocalWorkError> {
        let part = one["part"].as_str().unwrap_or("").trim();
        if part.is_empty() {
            return Err(LocalWorkError::NoPart);
        }
        let outcome = match one["result"].as_str() {
            Some("pass") => Outcome::Pass,
            Some("fail") => Outcome::Fail,
            Some("yours") => Outcome::Yours,
            Some(other) => {
                return Err(LocalWorkError::BadResult {
                    part: part.into(),
                    result: other.into(),
                })
            }
            None => {
                return Err(LocalWorkError::BadResult {
                    part: part.into(),
                    result: String::new(),
                })
            }
        };
        Ok(Part {
            what: part.into(),
            outcome,
            why: one["why"].as_str().unwrap_or("").trim().into(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteBlock {
    Allow,
    Block,
    ClearAndAllow,
}

pub struct LocalWorkRule;

impl LocalWorkRule {
    pub const STARTED: &'static str = "started";

    pub fn parse_parts(body: &Value) -> Result<Vec<Part>, LocalWorkError> {
        let Some(list) = body["parts"].as_array() else {
            return Err(LocalWorkError::NoList);
        };
        let parts = list.iter().map(Part::of).collect::<Result<Vec<_>, _>>()?;
        if parts.is_empty() {
            return Err(LocalWorkError::Empty);
        }
        Ok(parts)
    }

    pub fn passed(parts: &[Part]) -> Vec<String> {
        parts
            .iter()
            .filter(|part| part.outcome == Outcome::Pass)
            .map(|part| part.what.clone())
            .collect()
    }

    pub fn failed(parts: &[Part]) -> Option<&Part> {
        parts.iter().find(|one| one.outcome == Outcome::Fail)
    }

    pub fn shows_failed(step: Option<&str>) -> bool {
        matches!(step, Some("local" | "over"))
    }

    pub fn yours(parts: &[Part]) -> Option<String> {
        let words: Vec<&str> = parts
            .iter()
            .filter(|one| one.outcome == Outcome::Yours)
            .map(|one| one.what.as_str())
            .collect();
        (!words.is_empty()).then(|| words.join("; "))
    }

    pub fn waiting_skill(raw: &str) -> Option<String> {
        let kept: Value = serde_json::from_str(raw).ok()?;
        kept["skill"]
            .as_str()
            .filter(|skill| !skill.is_empty())
            .map(|skill| skill.strip_prefix("prw:").unwrap_or(skill).to_string())
    }

    pub fn note_blocks(raw: Option<&str>, folder_state: &str) -> NoteBlock {
        let Some(raw) = raw else {
            return NoteBlock::Allow;
        };
        if raw == Self::STARTED {
            return NoteBlock::Block;
        }
        let Ok(kept) = serde_json::from_str::<Value>(raw) else {
            return NoteBlock::Block;
        };
        if kept["state"].as_str() == Some(folder_state) {
            NoteBlock::Block
        } else {
            NoteBlock::ClearAndAllow
        }
    }

    pub fn should_start(at_local: bool, blocked: bool, has_file: bool) -> bool {
        at_local && !blocked && !has_file
    }

    pub fn missing_skill_note(skill: &str, folder_state: &str) -> String {
        json!({"skill": skill, "state": folder_state}).to_string()
    }
}

#[cfg(test)]
#[path = "tests/localwork.rs"]
mod tests;
