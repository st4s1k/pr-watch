use serde_json::{json, Value};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct World {
    pub held_dir: PathBuf,
    pub sessions: String,
    pub prw: PathBuf,
}

impl World {
    pub fn live() -> World {
        let prw = crate::ship::prw::Prw::fallback_program();
        let sessions = Command::new(&prw)
            .args(["sessions", "--json"])
            .output()
            .map(|o| o.stdout)
            .unwrap_or_default();
        World {
            held_dir: std::env::temp_dir().join("dev-guard-held"),
            sessions: String::from_utf8_lossy(&sessions).into(),
            prw,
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
        let guard_args = session_guard(&self.sessions, to)?;
        let message = input
            .get("message")
            .or_else(|| input.get("Message"))
            .and_then(Value::as_str)?;
        let lines = session_refusals(&self.prw, message, &guard_args);
        if lines.is_empty() || already_held(&tool, &input, &self.held_dir) {
            return None;
        }
        Some(format!(
            "held once: check these, then send the same call again.\n{}",
            lines.join("\n")
        ))
    }
}

pub fn parse_guard_args(command: &str) -> Option<Vec<String>> {
    let words = split_guard_words(command)?;
    let bin = words.first()?;
    let base = bin.rsplit(['/', '\\']).next().unwrap_or(bin);
    if !matches!(
        base,
        "prw" | "pr-watch" | "ticket-workflow" | "prw.exe" | "pr-watch.exe" | "ticket-workflow.exe"
    ) {
        return None;
    }
    let limits = match words.as_slice() {
        [_, guard, limits] if guard == "guard" => limits,
        [_, guard, flag, cli, limits]
            if guard == "guard" && flag == "--cli" && prw_core::cli::Cli::parse(cli).is_some() =>
        {
            limits
        }
        _ => return None,
    };
    let parsed: Value = serde_json::from_str(limits).ok()?;
    if !parsed.is_object() {
        return None;
    }
    Some(words[1..].to_vec())
}

fn split_guard_words(command: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut has_word = false;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' => {
                if has_word {
                    words.push(std::mem::take(&mut current));
                    has_word = false;
                }
            }
            '\'' => {
                has_word = true;
                let mut closed = false;
                for q in chars.by_ref() {
                    if q == '\'' {
                        closed = true;
                        break;
                    }
                    if q == '\0' {
                        return None;
                    }
                    current.push(q);
                }
                if !closed {
                    return None;
                }
            }
            '"' => {
                has_word = true;
                let mut closed = false;
                while let Some(q) = chars.next() {
                    match q {
                        '"' => {
                            closed = true;
                            break;
                        }
                        '\\' => {
                            let next = chars.next()?;
                            if !matches!(next, '"' | '\\') {
                                return None;
                            }
                            current.push(next);
                        }
                        '$' | '`' | '\0' | '\n' | '\r' => return None,
                        _ => current.push(q),
                    }
                }
                if !closed {
                    return None;
                }
            }
            '\\' => {
                if chars.next()? != '\'' {
                    return None;
                }
                has_word = true;
                current.push('\'');
            }
            ';' | '&' | '|' | '<' | '>' | '(' | ')' | '$' | '`' | '\n' | '\r' | '#' | '\0'
            | '*' | '?' | '[' | ']' | '~' | '!' => return None,
            _ => {
                has_word = true;
                current.push(c);
            }
        }
    }
    if has_word {
        words.push(current);
    }
    (!words.is_empty()).then_some(words)
}

fn session_guard(sessions: &str, id: &str) -> Option<Vec<String>> {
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
        .find_map(|h| h["command"].as_str().and_then(parse_guard_args))
}

fn is_agy_guard(args: &[String]) -> bool {
    args.get(1).map(String::as_str) == Some("--cli")
        && args.get(2).map(String::as_str) == Some("agy")
}

fn session_refusals(prw: &Path, message: &str, guard_args: &[String]) -> Vec<String> {
    let agy = is_agy_guard(guard_args);
    let mut calls: Vec<Value> = message
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|c| !c.contains('\n') && !has_placeholder(c))
        .map(|c| {
            if agy {
                json!({"toolCall": {"name": "run_command", "args": {"CommandLine": c}}})
            } else {
                json!({"tool_name": "Bash", "tool_input": {"command": c}})
            }
        })
        .collect();
    let paths = message
        .split(|c: char| c.is_whitespace() || "`'\",;()".contains(c))
        .filter(|w| w.contains('/') && w.starts_with(['/', '~', '$']));
    calls.extend(paths.map(|p| {
        if agy {
            json!({"toolCall": {"name": "write_file", "args": {"Path": p}}})
        } else {
            json!({"tool_name": "Write", "tool_input": {"file_path": p}})
        }
    }));
    calls
        .iter()
        .filter_map(|call| try_guard(prw, guard_args, call, agy))
        .collect()
}

fn has_placeholder(text: &str) -> bool {
    lazy_regex::regex!(r"<[A-Za-z][\w .-]*>").is_match(text)
}

fn try_guard(prw: &Path, guard_args: &[String], call: &Value, agy: bool) -> Option<String> {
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
    let out = run_guard(prw, guard_args, call, &trial);
    let _ = std::fs::remove_dir_all(&trial);
    let out = out?;
    if agy && out.status.code() == Some(0) {
        let reply: Value = serde_json::from_slice(&out.stdout).ok()?;
        if reply["decision"].as_str() == Some("deny") {
            let reason = reply["reason"].as_str().unwrap_or("").trim();
            return Some(format!("session guard: {reason}"));
        }
    }
    (out.status.code() == Some(2)).then(|| {
        format!(
            "session guard: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )
    })
}

fn run_guard(
    prw: &Path,
    guard_args: &[String],
    call: &Value,
    state: &Path,
) -> Option<std::process::Output> {
    let mut child = Command::new(prw)
        .args(guard_args)
        .env("PRW_STATE_DIR", state)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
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
