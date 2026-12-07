use std::path::Path;
use std::time::Duration;

use serde_json::{json, Map, Value};

use crate::cli::modelflags::ModelFlags;
use crate::cli::Cli;
use crate::TurnError;

pub const TOOLS: [&str; 4] = ["Read", "Glob", "Grep", "Skill"];

pub struct Turn<'a> {
    pub cli: Cli,
    pub name: &'a str,
    pub prompt: &'a str,
    pub folder: &'a Path,
    pub flags: &'a ModelFlags,
    pub limit: Duration,
}

pub(crate) fn agy_response(raw: &str) -> String {
    serde_json::from_str::<Value>(raw)
        .ok()
        .and_then(|parsed| parsed["response"].as_str().map(str::to_string))
        .unwrap_or_else(|| raw.to_string())
}

pub(crate) fn agy_args(turn: &Turn) -> Vec<String> {
    let timeout = format!("{}s", turn.limit.as_secs().max(1));
    let mut settings = Map::new();
    settings.insert(
        "trustedWorkspaces".into(),
        json!([turn.folder.display().to_string()]),
    );
    settings.insert("permissions".into(), json!({"deny": ["command(*)"]}));
    if let Some(orchestrator) = &turn.flags.orchestrator {
        settings.insert("orchestrator".into(), orchestrator.clone());
    }
    let mut args = vec![
        "-p".into(),
        turn.prompt.into(),
        "--output-format".into(),
        "json".into(),
        "--print-timeout".into(),
        timeout,
        "--disable-slash-commands".into(),
        "--settings".into(),
        Value::Object(settings).to_string(),
    ];
    for (flag, value) in [
        ("--model", turn.flags.model.as_str()),
        ("--effort", turn.flags.effort.as_str()),
    ] {
        if !value.is_empty() {
            args.push(flag.into());
            args.push(value.into());
        }
    }
    args
}

pub(crate) fn ask(turn: &Turn) -> Result<String, TurnError> {
    turn.cli.provider().turn(turn)
}

#[cfg(test)]
#[path = "tests/turn.rs"]
mod tests;
