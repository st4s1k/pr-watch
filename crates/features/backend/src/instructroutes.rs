use std::collections::HashMap;

use prw_sessions::learned::LearnedRules;
use prw_tickets::{Drafts, Instructions};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::runtime::AppRuntime;

type Change = fn(&StateDir, &Value) -> Result<(), prw_tickets::InstructionsError>;

pub struct InstructRoutes;

impl InstructRoutes {
    pub fn list(state_dir: &StateDir) -> (u16, Value) {
        (200, Instructions { state_dir }.listed())
    }

    pub fn add(state_dir: &StateDir, request: &Value) -> (u16, Value) {
        Self::apply(state_dir, request, |dir, asked| {
            Instructions { state_dir: dir }.add(asked)
        })
    }

    pub fn edit(state_dir: &StateDir, request: &Value) -> (u16, Value) {
        Self::apply(state_dir, request, |dir, asked| {
            Instructions { state_dir: dir }.edit(asked)
        })
    }

    pub fn remove(state_dir: &StateDir, request: &Value) -> (u16, Value) {
        Self::apply(state_dir, request, |dir, asked| {
            Instructions { state_dir: dir }.remove(asked)
        })
    }

    pub fn mine(state_dir: &StateDir, request: &Value) -> (u16, Value) {
        Self::apply(state_dir, request, |dir, asked| {
            Instructions { state_dir: dir }.choose_mine(asked)
        })
    }

    pub fn edit_learned(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let scope = request["scope"].as_str().unwrap_or("").trim().to_string();
        let text = request["text"].as_str().unwrap_or("").to_string();
        let state_dir = runtime.state_dir.clone();
        let result = runtime.write_blocking(move |db| {
            LearnedRules::replace_text(db, &state_dir, &scope, &text, clock::now())
        });
        Self::learned_reply(&runtime.state_dir, result.map(|inner| inner.map(|_| ())))
    }

    pub fn remove_learned(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let scope = request["scope"].as_str().unwrap_or("").trim().to_string();
        let state_dir = runtime.state_dir.clone();
        let result = runtime.write_blocking(move |db| {
            LearnedRules::clear_scope(db, &state_dir, &scope, clock::now())
        });
        Self::learned_reply(&runtime.state_dir, result.map(|inner| inner.map(|_| ())))
    }

    fn learned_reply(
        state_dir: &StateDir,
        result: Result<Result<(), prw_types::failure::Failure>, crate::error::Write>,
    ) -> (u16, Value) {
        let mut said = Instructions { state_dir }.listed();
        match result {
            Ok(Ok(())) => {
                said["ok"] = json!(true);
                (200, said)
            }
            Ok(Err(why)) => {
                said["ok"] = json!(false);
                said["message"] = json!(why.line);
                (400, said)
            }
            Err(why) => {
                said["ok"] = json!(false);
                said["message"] = json!(why.to_string());
                (500, said)
            }
        }
    }

    fn apply(state_dir: &StateDir, request: &Value, change: Change) -> (u16, Value) {
        let result = change(state_dir, request);
        let mut said = Instructions { state_dir }.listed();
        said["ok"] = json!(result.is_ok());
        if let Err(message) = &result {
            said["message"] = json!(message.to_string());
        }
        (if result.is_ok() { 200 } else { 400 }, said)
    }

    pub fn draft(state_dir: &StateDir, ask: &HashMap<String, String>) -> (u16, Value) {
        let text = |name: &str| ask.get(name).cloned().unwrap_or_default();
        Drafts {
            state_dir,
            key: &text("key"),
        }
        .read(&text("name"))
    }
}

#[cfg(test)]
#[path = "tests/learnedroutes.rs"]
mod tests;
