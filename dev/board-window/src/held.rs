// The dev chat's second guard (`dev-guard`): a message to a PR Watch session is held once with the refusals of that
// session's own guard, so a command or path the session's guard would refuse is caught before it is sent. The same call
// sent again passes (the maintainer, 2026-11-03: "Queue it"). Hooks only stop damage (decisions/hooks-only-stop-damage-style-rules-are-no-hook.md):
// a quiz is never held.
use regex::Regex;
use serde_json::{json, Value};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where things are; the binary fills it from the machine, a test from a made-up world
pub struct World {
    pub held_dir: PathBuf,
    /// `prw sessions --json`'s text
    pub sessions: String,
}

impl World {
    pub fn live() -> World {
        let sessions = Command::new("prw")
            .args(["sessions", "--json"])
            .output()
            .map(|o| o.stdout)
            .unwrap_or_default();
        World {
            held_dir: std::env::temp_dir().join("dev-guard-held"),
            sessions: String::from_utf8_lossy(&sessions).into(),
        }
    }

    /// The hold's text for this call, or None to let it pass (a call already held once passes)
    pub fn hold(&self, hook: &Value) -> Option<String> {
        if hook.get("tool_name")?.as_str()? != "SendMessage" {
            return None;
        }
        let input = hook.get("tool_input")?;
        let to = input.get("to")?.as_str()?.trim_start_matches("uds:");
        let guard = session_guard(&self.sessions, to)??;
        let lines = session_refusals(input.get("message")?.as_str()?, &guard);
        if lines.is_empty() || already_held(hook, &self.held_dir) {
            return None;
        }
        Some(format!(
            "held once: check these, then send the same call again.\n{}",
            lines.join("\n")
        ))
    }
}

// The session's guard hook command out of its live launch, by the session's id
// None: no such session. Some(None): a session with no guard hook
fn session_guard(sessions: &str, id: &str) -> Option<Option<String>> {
    let all: Value = serde_json::from_str(sessions).ok()?;
    let session = all
        .get("sessions")?
        .as_array()?
        .iter()
        .find(|s| s["id"] == id)?;
    let args = session["command"].as_array().cloned().unwrap_or_default();
    let settings = args
        .iter()
        .position(|a| a == "--settings")
        .and_then(|i| args.get(i + 1))
        .and_then(Value::as_str);
    let settings: Value = settings
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or(Value::Null);
    let hooks = settings["hooks"]["PreToolUse"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    Some(
        hooks
            .iter()
            .flat_map(|e| e["hooks"].as_array().into_iter().flatten())
            .find_map(|h| {
                h["command"]
                    .as_str()
                    .filter(|c| c.contains(" guard "))
                    .map(String::from)
            }),
    )
}

// A `command` in backticks is tried as a Bash call, a path as a Write; the guard's reason for each refusal
fn session_refusals(message: &str, guard: &str) -> Vec<String> {
    let mut calls: Vec<Value> = message
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|c| !c.contains('\n') && !has_placeholder(c))
        .map(|c| json!({"tool_name": "Bash", "tool_input": {"command": c}}))
        .collect();
    let paths = message
        .split(|c: char| c.is_whitespace() || "`'\",;()".contains(c))
        .filter(|w| w.contains('/') && w.starts_with(['/', '~', '$']));
    calls.extend(paths.map(|p| json!({"tool_name": "Write", "tool_input": {"file_path": p}})));
    calls
        .iter()
        .filter_map(|call| try_guard(guard, call))
        .collect()
}

// A `<word>` is a blank for the reader to fill in, not a redirect: such a text is not a command to try
fn has_placeholder(text: &str) -> bool {
    Regex::new(r"<[A-Za-z][\w .-]*>")
        .expect("pattern")
        .is_match(text)
}

// The trial runs on a state folder of its own, so the guard's refusal record never reaches the installed PR Watch.
// The one file the guard reads for its answer (`lent.json`, the handed changes) is copied in.
fn try_guard(guard: &str, call: &Value) -> Option<String> {
    let trial = std::env::temp_dir().join(
        format!(
            "dev-guard-trial-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        )
        .replace(['(', ')'], ""),
    );
    std::fs::create_dir_all(&trial).ok()?;
    let real = std::env::var_os("PRW_STATE_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".pr-watch")));
    if let Some(real) = real {
        let _ = std::fs::copy(real.join("lent.json"), trial.join("lent.json"));
    }
    let out = run_guard(guard, call, &trial);
    let _ = std::fs::remove_dir_all(&trial);
    let out = out?;
    (out.status.code() == Some(2)).then(|| {
        format!(
            "session guard: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )
    })
}

fn run_guard(guard: &str, call: &Value, state: &Path) -> Option<std::process::Output> {
    let mut child = Command::new("sh")
        .args(["-c", guard])
        .env("PRW_STATE_DIR", state)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    child
        .stdin
        .take()?
        .write_all(call.to_string().as_bytes())
        .ok()?;
    child.wait_with_output().ok()
}

// True when this exact call was held before; else it is marked held
fn already_held(hook: &Value, dir: &Path) -> bool {
    let mut h = DefaultHasher::new();
    hook["tool_name"].hash(&mut h);
    hook["tool_input"].to_string().hash(&mut h);
    let mark = dir.join(format!("{:016x}", h.finish()));
    let seen = mark.exists();
    if !seen {
        let _ = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&mark, ""));
    }
    seen
}
