//! One-off Claude turns: `claude -p` once, with a prompt and a short list of tools, and its answer back. No window, no
//! tmux session, nothing kept of the conversation. For a question PR Watch asks Claude itself, such as sorting a
//! story's subtasks, never for work a person follows (that is a session).
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::process::{self, Failed};
use crate::session::env;
use crate::{programs, TurnError};

/// What a one-off turn may use: read, never write; the Skill tool so your instructions' skills load.
pub const TOOLS: [&str; 4] = ["Read", "Glob", "Grep", "Skill"];

/// The turn's words: what it is for (its name in Claude Code's list), the prompt, the folder it runs in, the model
/// and effort ("" is Claude Code's own) and how long it may take.
pub struct Turn<'a> {
    pub name: &'a str,
    pub prompt: &'a str,
    pub folder: &'a Path,
    pub model: (&'a str, &'a str),
    pub limit: Duration,
}

/// The turn's answer. An error says why there is none: no `claude`, a failure, a stop at the limit.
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
