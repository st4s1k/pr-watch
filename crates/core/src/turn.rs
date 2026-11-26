#![allow(clippy::disallowed_methods)]
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::process::{self, Failed};
use crate::session::env;
use crate::{programs, TurnError};

pub const TOOLS: [&str; 4] = ["Read", "Glob", "Grep", "Skill"];

pub struct Turn<'a> {
    pub name: &'a str,
    pub prompt: &'a str,
    pub folder: &'a Path,
    pub model: (&'a str, &'a str),
    pub limit: Duration,
}

pub fn ask(turn: &Turn) -> Result<String, TurnError> {
    let claude = programs::find("claude").ok_or(TurnError::NoClaudeCode)?;
    let tools = TOOLS.join(",");
    let mut command = Command::new(claude);
    env::quiet(&mut command)
        .args(["-p", turn.prompt, "--name", turn.name, "--tools", &tools])
        .arg("--allowedTools")
        .args(TOOLS)
        .args(["--permission-mode", "dontAsk", "--strict-mcp-config"]);
    for (flag, value) in [("--model", turn.model.0), ("--effort", turn.model.1)] {
        if !value.is_empty() {
            command.args([flag, value]);
        }
    }
    command.current_dir(turn.folder);
    match process::run(command, "claude", turn.limit) {
        Ok(reply) => Ok(reply.out),
        Err(Failed::TimedOut) => Err(TurnError::TurnTimedOut(turn.name.to_string())),
        Err(Failed::Said(why)) => Err(TurnError::Said(why)),
    }
}
