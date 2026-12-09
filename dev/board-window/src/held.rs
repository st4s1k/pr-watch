use serde_json::{json, Value};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct World {
    pub held_dir: PathBuf,
    pub sessions: String,
}

impl World {
    pub fn live() -> World {
        let sessions = Command::new(crate::ship::prw::Prw::fallback_program())
            .args(["sessions", "--json"])
            .output()
            .map(|o| o.stdout)
            .unwrap_or_default();
        World {
            held_dir: std::env::temp_dir().join("dev-guard-held"),
            sessions: String::from_utf8_lossy(&sessions).into(),
        }
    }

    pub fn for_message(hook: &Value) -> Option<World> {
        let (tool, _) = crate::devchat::DevChat::tool_and_input(hook)?;
        Self::sends(&tool).then(Self::live)
    }

    fn sends(tool: &str) -> bool {
        matches!(tool, "SendMessage" | "send_message")
    }

    pub fn hold(&self, hook: &Value) -> Option<String> {
        let (tool, input) = crate::devchat::DevChat::tool_and_input(hook)?;
        if !Self::sends(&tool) {
            return None;
        }
        let to = input
            .get("to")
            .or_else(|| input.get("Recipient"))
            .and_then(Value::as_str)?
            .trim_start_matches("uds:");
        let guard = session_guard(&self.sessions, to)?;
        let message = input
            .get("message")
            .or_else(|| input.get("Message"))
            .and_then(Value::as_str)?;
        let lines = session_refusals(message, &guard);
        if lines.is_empty() || already_held(&tool, &input, &self.held_dir) {
            return None;
        }
        Some(format!(
            "held once: check these, then send the same call again.\n{}",
            lines.join("\n")
        ))
    }
}

fn session_guard(sessions: &str, id: &str) -> Option<String> {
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
    hooks
        .iter()
        .flat_map(|e| e["hooks"].as_array().into_iter().flatten())
        .find_map(|h| {
            h["command"]
                .as_str()
                .filter(|c| c.contains(" guard "))
                .map(String::from)
        })
}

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

fn has_placeholder(text: &str) -> bool {
    lazy_regex::regex!(r"<[A-Za-z][\w .-]*>").is_match(text)
}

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

fn already_held(tool: &str, input: &Value, dir: &Path) -> bool {
    let mut h = DefaultHasher::new();
    tool.hash(&mut h);
    input.to_string().hash(&mut h);
    let mark = dir.join(format!("{:016x}", h.finish()));
    let seen = mark.exists();
    if !seen {
        let _ = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&mark, ""));
    }
    seen
}
