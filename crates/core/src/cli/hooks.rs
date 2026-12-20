use std::path::Path;

use serde_json::{json, Value};

pub struct Hooks;

impl Hooks {
    pub fn claude_events(prw: &Path, id: &str, guard: Option<&str>) -> Value {
        let event = |word: &str| json!([{"type": "command", "command": format!("\"{}\" event {id} {word}", prw.display())}]);
        let story = |word: &str| format!("\"{}\" event {id} {word}", prw.display());
        let mut hooks = json!({
            "SessionStart": [{"hooks": event("start")}],
            "UserPromptSubmit": [{"hooks": [{"type": "command", "command": story("prompt")}]}],
            "Stop": [{"hooks": event("stop")}],
            "Notification": [
                {"matcher": "permission_prompt", "hooks": event("approval")},
                {"matcher": "idle_prompt", "hooks": event("idle")},
            ],
            "SessionEnd": [{"hooks": event("end")}],
            "PostToolUse": [{"matcher": "*", "hooks": event("tool")}],
        });
        if let Some(guard) = guard {
            hooks["PreToolUse"] =
                json!([{"matcher": "*", "hooks": [{"type": "command", "command": guard}]}]);
        }
        hooks
    }

    pub fn agy_file(prw: &Path, id: &str, guard: Option<&str>) -> Value {
        let cmd = |word: &str| format!("\"{}\" event {id} {word}", prw.display());
        let flat = |word: &str| json!([{"type": "command", "command": cmd(word)}]);
        let mut group = serde_json::Map::new();
        group.insert("SessionStart".into(), flat("start"));
        group.insert("PreInvocation".into(), flat("prompt"));
        group.insert(
            "PostToolUse".into(),
            json!([{"matcher": "*", "hooks": [{"type": "command", "command": cmd("tool")}]}]),
        );
        group.insert("Stop".into(), flat("stop"));
        let mut pre = Vec::new();
        if let Some(guard) = guard {
            pre.push(json!({"matcher": "*", "hooks": [{"type": "command", "command": guard}]}));
        }
        pre.push(json!({
            "matcher": "ask_question",
            "hooks": [{"type": "command", "command": cmd("ask")}],
        }));
        group.insert("PreToolUse".into(), Value::Array(pre));
        json!({"prw": Value::Object(group)})
    }

    pub fn claude_guard_settings(command: &str) -> String {
        let command = serde_json::to_string(command).unwrap_or_default();
        format!(
            r#"{{"hooks":{{"PreToolUse":[{{"matcher":"Bash|Monitor","hooks":[{{"type":"command","command":{command}}}]}}]}}}}"#
        )
    }

    pub fn agy_guard_hooks(command: &str) -> String {
        let command = serde_json::to_string(command).unwrap_or_default();
        format!(
            r#"{{"prw":{{"PreToolUse":[{{"matcher":"*","hooks":[{{"type":"command","command":{command}}}]}}]}}}}"#
        )
    }

    pub fn agy_stage_hooks(guard: &str, pre_invocation: &str) -> String {
        json!({
            "prw": {
                "PreToolUse": [{
                    "matcher": "*",
                    "hooks": [{"type": "command", "command": guard}]
                }],
                "PreInvocation": [{"type": "command", "command": pre_invocation}]
            }
        })
        .to_string()
    }
}
