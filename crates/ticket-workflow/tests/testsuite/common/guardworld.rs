use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde_json::{json, Value};
use testkit::{Run, Sandbox};

use super::PRW;

pub const KINDS: [&str; 6] = ["review", "fix", "conflict", "check", "plan", "build"];

pub fn review_sandbox() -> Sandbox {
    let pr_watch = testkit::sibling_bin(Path::new(PRW), "pr-watch", "pr-watch");
    Sandbox::new(pr_watch.to_str().unwrap())
}

pub fn has_bare_prw_command(text: &str) -> bool {
    for line in text.lines() {
        if line.contains("Bash(prw") || line.contains("`prw`") {
            return true;
        }
        let mut after = line;
        while let Some(at) = after.find("prw ") {
            let before = after[..at].chars().last();
            let rest = &after[at + 4..];
            after = rest;
            if before.is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '/' || c == '$') {
                continue;
            }
            if rest.starts_with(|c: char| c.is_ascii_lowercase()) {
                return true;
            }
        }
    }
    false
}

fn code_segments(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_fence = false;
    let mut open_ticks = 0usize;
    let mut current = String::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if open_ticks == 0 && trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            out.push(line.to_string());
            continue;
        }
        if trimmed.is_empty() {
            if open_ticks > 0 {
                out.push(std::mem::take(&mut current));
                open_ticks = 0;
            }
            continue;
        }
        let mut chars = line.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '`' {
                let mut count = 1usize;
                while chars.peek() == Some(&'`') {
                    chars.next();
                    count += 1;
                }
                if open_ticks == 0 {
                    open_ticks = count;
                } else if count == open_ticks {
                    out.push(std::mem::take(&mut current));
                    open_ticks = 0;
                } else {
                    for _ in 0..count {
                        current.push('`');
                    }
                }
            } else if open_ticks > 0 {
                current.push(ch);
            }
        }
        if open_ticks > 0 {
            current.push(' ');
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

pub fn code_commands(text: &str) -> BTreeSet<(String, String, String)> {
    let take_word = |token: &str| -> String {
        token
            .chars()
            .take_while(|c| c.is_ascii_lowercase() || *c == '-')
            .collect()
    };
    let mut found = BTreeSet::new();
    for line in code_segments(text) {
        for bin in ["pr-watch", "ticket-workflow"] {
            let prefix = format!("{bin} ");
            let mut after = line.as_str();
            while let Some(at) = after.find(&prefix) {
                let before = after[..at].chars().last();
                let rest = &after[at + prefix.len()..];
                after = rest;
                if before.is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '/' || c == '$') {
                    continue;
                }
                let word = take_word(rest);
                if word.is_empty() {
                    continue;
                }
                let mut form = String::new();
                if ["guard", "jira", "review", "read", "writing"].contains(&word.as_str()) {
                    if let Some(next) = rest[word.len()..].strip_prefix(' ') {
                        form = take_word(next);
                    }
                }
                found.insert((bin.to_string(), word, form));
            }
        }
    }
    found
}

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

pub fn hook(s: &Sandbox, limits: &str, call: &Value) -> Run {
    s.prw_with(&[], &call.to_string(), &["guard", limits])
}

pub fn bash(s: &Sandbox, limits: &str, folder: &str, command: &str) -> Run {
    hook(
        s,
        limits,
        &json!({"tool_name": "Bash", "tool_input": {"command": command, "description": "Run command — to check state"}, "cwd": folder}),
    )
}

pub fn prw_apart(s: &Sandbox, stdin: &str, args: &[&str]) -> Run {
    let apart = s.root().join("apart");
    fs::create_dir_all(&apart).expect("an apart temp folder");
    let apart = apart.to_string_lossy();
    s.prw_with(
        &[("TMPDIR", &apart), ("TEMP", &apart), ("TMP", &apart)],
        stdin,
        args,
    )
}

pub fn refused(run: &Run) -> bool {
    run.code == 2 && run.err.lines().count() == 1 && !run.err.trim().is_empty()
}

pub fn claude_temp_path(s: &Sandbox, session: &str, tail: &str) -> String {
    let apart = s.root().join("apart");
    let root = prw_core::cli::claude::Claude::own_temp_root_for(
        prw_types::System::current(),
        prw_types::computer::Computer::user_id(),
        &apart,
        None,
    );
    let path = root.join("-proj").join(session).join(tail);
    prw_types::hostpath::HostPath::to_slashes(&path.to_string_lossy())
}
