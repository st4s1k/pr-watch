//! One tool call, Claude Code's hook input: what the tool is, and the rule for it.
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::bash;
use crate::limits::Limits;

const READERS: [&str; 4] = ["Read", "Glob", "Grep", "LS"];
const WRITERS: [&str; 4] = ["Write", "Edit", "MultiEdit", "NotebookEdit"];
/// A tool of an MCP server whose name says it merges, pushes, deletes or changes Jira.
const GITHUB_WRITES: [&str; 6] = [
    "merge",
    "push_files",
    "create_or_update_file",
    "delete_file",
    "create_branch",
    "delete_branch",
];
const JIRA_WRITES: [&str; 8] = [
    "create",
    "edit",
    "update",
    "delete",
    "transition",
    "add",
    "assign",
    "link",
];

/// Why the call may not run, or `Ok(heavy)`: true when it is a build that waits while the computer is loaded.
pub fn check(call: &Value, limits: &Limits) -> Result<bool, String> {
    let tool = call["tool_name"].as_str().unwrap_or_default();
    let input = &call["tool_input"];
    let cwd = call["cwd"]
        .as_str()
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("/"));
    match tool {
        "Bash" | "Monitor" => {
            bash::check(input["command"].as_str().unwrap_or_default(), &cwd, limits)
        }
        t if READERS.contains(&t) => {
            read(input, &cwd, call["session_id"].as_str(), limits).map(|()| false)
        }
        t if WRITERS.contains(&t) => {
            write(input, &cwd, call["session_id"].as_str(), limits).map(|()| false)
        }
        t if t.starts_with("mcp__") => server(t).map(|()| false),
        _ => Ok(false),
    }
}

fn read(input: &Value, cwd: &Path, session: Option<&str>, limits: &Limits) -> Result<(), String> {
    let path = input["file_path"]
        .as_str()
        .or(input["path"].as_str())
        .unwrap_or(".");
    if limits.may_read(path, cwd) || limits.is_own_tool_output(path, cwd, session) {
        Ok(())
    } else {
        Err(format!(
            "{path} is outside your folders; read only inside them"
        ))
    }
}

fn write(input: &Value, cwd: &Path, session: Option<&str>, limits: &Limits) -> Result<(), String> {
    let path = input["file_path"]
        .as_str()
        .or(input["notebook_path"].as_str())
        .unwrap_or_default();
    if !path.is_empty()
        && (limits.may_write(path, cwd) || limits.is_own_scratchpad(path, cwd, session))
    {
        Ok(())
    } else {
        Err(format!(
            "{path} is outside your folders; write only inside them"
        ))
    }
}

fn server(tool: &str) -> Result<(), String> {
    let name = tool.to_lowercase();
    let verb = name.rsplit("__").next().unwrap_or_default();
    let github = name.contains("github") && GITHUB_WRITES.iter().any(|word| verb.contains(word));
    let jira = name.contains("jira") && JIRA_WRITES.iter().any(|word| verb.contains(word));
    if github || jira {
        return Err("that tool changes GitHub or Jira; PR Watch does that".into());
    }
    Ok(())
}
