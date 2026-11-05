//! What the guard's tests share: the hook as Claude Code runs it, a worktree for the session, the limits of a kind.
use std::fs;

use serde_json::{json, Value};
use testkit::{Run, Sandbox};

use super::PRW;

/// The kinds of session.
pub const KINDS: [&str; 7] = [
    "review", "fix", "conflict", "check", "plan", "build", "chat",
];

/// A sandbox with a worktree for the session to work in.
pub fn world() -> (Sandbox, String) {
    let s = Sandbox::new(PRW);
    let work = s.home().join("work");
    fs::create_dir_all(&work).expect("a worktree");
    fs::write(work.join("a.txt"), "a\n").expect("a file");
    let folder = work.to_string_lossy().into_owned();
    (s, folder)
}

pub fn limits(kind: &str, folder: &str, jira_keys: &[&str]) -> String {
    json!({"kind": kind, "folders": [folder], "jira_keys": jira_keys}).to_string()
}

/// The hook as Claude Code runs it: the call on stdin, the limits as the one argument.
pub fn hook(s: &Sandbox, limits: &str, call: Value) -> Run {
    s.prw_with(&[], &call.to_string(), &["guard", limits])
}

pub fn bash(s: &Sandbox, limits: &str, folder: &str, command: &str) -> Run {
    hook(
        s,
        limits,
        json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder}),
    )
}

/// A refusal: exit 2 and one line.
pub fn refused(run: &Run) -> bool {
    run.code == 2 && run.err.lines().count() == 1 && !run.err.trim().is_empty()
}
