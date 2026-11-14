//! The skill of Start in my session, picked in Settings › Tickets: kept beside your instructions in
//! `instructions/mine.json` ({"skill"}), one line in the settings log for each change.

use crate::InstructionsError;
use prw_core::log::{self, Logs};
use prw_core::statedir::StateDir;
use serde_json::{json, Value};

use crate::instructions::{folder, gone, skills};

fn file(state_dir: &StateDir) -> std::path::PathBuf {
    folder(state_dir).join("mine.json")
}

/// The skill picked, "" for none.
fn picked(state_dir: &StateDir) -> String {
    std::fs::read_to_string(file(state_dir))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|kept| kept["skill"].as_str().map(String::from))
        .unwrap_or_default()
}

/// Settings' row: {"skill", "gone": its words when it is no longer installed, else ""}.
pub fn shown(state_dir: &StateDir) -> Value {
    let skill = picked(state_dir);
    let missing = if skill.is_empty() {
        String::new()
    } else {
        gone(state_dir, &json!({"kind": "skill", "value": skill}))
    };
    json!({"skill": skill, "gone": missing})
}

/// Settings' pick ({"skill"}, "" for none): refused for a skill that is not installed.
pub fn choose(state_dir: &StateDir, asked: &Value) -> Result<(), InstructionsError> {
    let skill = asked["skill"].as_str().unwrap_or("").trim().to_string();
    if !skill.is_empty() && !skills().contains(&skill) {
        return Err(InstructionsError::NoSkill(skill.to_string()));
    }
    if picked(state_dir) == skill {
        return Ok(());
    }
    std::fs::create_dir_all(folder(state_dir))
        .and_then(|()| std::fs::write(file(state_dir), json!({"skill": skill}).to_string()))
        .map_err(|why| InstructionsError::Refused(format!("your pick is not saved: {why}")))?;
    let said = if skill.is_empty() { "none" } else { &skill };
    Logs::new(state_dir).line(
        log::SETTINGS,
        &format!("config changed: Start in my session: {said}"),
    );
    Ok(())
}

const PICK_FIRST: &str = "Pick your skill first: Settings › Tickets › Start in my session";

/// The skill Start in my session opens, or why it cannot: none picked, or the one picked is no longer installed.
pub fn usable(state_dir: &StateDir) -> Result<String, InstructionsError> {
    let skill = picked(state_dir);
    if skill.is_empty() {
        return Err(InstructionsError::Refused(PICK_FIRST.into()));
    }
    let missing = gone(state_dir, &json!({"kind": "skill", "value": skill}));
    if missing.is_empty() {
        return Ok(skill);
    }
    let mut first = missing.chars();
    Err(InstructionsError::Refused(
        first.next().map_or(String::new(), |letter| {
            letter.to_uppercase().collect::<String>() + first.as_str()
        }),
    ))
}
