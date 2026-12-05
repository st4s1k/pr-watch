use serde_json::Value;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub const NAME: &str = "pr-watch-dev";

pub struct DevChat;

impl DevChat {
    pub fn is_agy(hook: &Value) -> bool {
        hook.get("toolCall").is_some()
            || hook.get("conversationId").is_some()
            || hook.get("transcriptPath").is_some()
            || hook.get("hookEventName").is_some()
    }

    pub fn context_output(agy: bool, claude_event: &str, text: &str) -> Value {
        if agy {
            serde_json::json!({ "injectSteps": [{ "systemMessage": { "systemMessage": text } }] })
        } else {
            serde_json::json!({ "hookSpecificOutput": { "hookEventName": claude_event, "additionalContext": text } })
        }
    }

    pub fn tool_and_input(hook: &Value) -> Option<(&str, &Value)> {
        if let Some(call) = hook.get("toolCall") {
            Some((call.get("name")?.as_str()?, call.get("args")?))
        } else {
            Some((hook.get("tool_name")?.as_str()?, hook.get("tool_input")?))
        }
    }

    pub fn transcript_path(hook: &Value) -> Option<&str> {
        hook["transcript_path"]
            .as_str()
            .or_else(|| hook["transcriptPath"].as_str())
    }

    pub fn session_id(hook: &Value) -> Option<&str> {
        hook["session_id"]
            .as_str()
            .or_else(|| hook["conversationId"].as_str())
    }

    pub fn name(hook: &Value) -> Option<String> {
        if let Some(title) = hook["session_title"].as_str() {
            return Some(title.to_string());
        }
        let log = std::fs::read_to_string(transcript_of(hook)?).ok()?;
        log.lines()
            .rev()
            .filter(|l| l.contains("\"custom-title\""))
            .find_map(|l| {
                let record: Value = serde_json::from_str(l).ok()?;
                (record["type"] == "custom-title")
                    .then(|| record["customTitle"].as_str().map(String::from))?
            })
    }

    fn tmux_is_dev_chat() -> bool {
        if std::env::var_os("TMUX").is_none() {
            return false;
        }
        let Ok(out) = Command::new("tmux")
            .args(["display-message", "-p", "#S"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
        let name = String::from_utf8_lossy(&out.stdout);
        let name = name.trim();
        Self::is_name(name) || name == crate::watchdog::handover::HANDOVER_SESSION
    }

    pub fn is(hook: &Value) -> bool {
        std::env::var_os("PRW_DEV_CHAT").is_some_and(|v| v == "1")
            || Self::name(hook).is_some_and(|name| Self::is_name(&name))
            || Self::tmux_is_dev_chat()
    }

    pub fn is_name(name: &str) -> bool {
        name == NAME
            || name
                .strip_prefix(NAME)
                .and_then(|rest| rest.strip_prefix('-'))
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    }
}

fn transcript_of(hook: &Value) -> Option<PathBuf> {
    if let Some(path) = DevChat::transcript_path(hook) {
        return Some(path.into());
    }
    let home = std::env::var_os("HOME")?;
    if let Some(id) = hook["session_id"]
        .as_str()
        .filter(|i| !i.is_empty() && !i.contains(['/', '.']))
    {
        let projects = std::path::Path::new(&home).join(".claude/projects");
        if let Some(found) = std::fs::read_dir(projects)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|d| d.path().join(format!("{id}.jsonl")))
            .find(|p| p.exists())
        {
            return Some(found);
        }
    }
    let id = hook["conversationId"]
        .as_str()
        .filter(|i| !i.is_empty() && !i.contains(['/', '.']))?;
    let agy = std::path::Path::new(&home)
        .join(".gemini/antigravity-cli/brain")
        .join(id)
        .join(".system_generated/logs/transcript_full.jsonl");
    agy.exists().then_some(agy)
}
