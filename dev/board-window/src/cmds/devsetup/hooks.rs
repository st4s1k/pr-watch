use super::Setup;
use serde_json::{json, Map, Value};
use std::fs;

type Hooks = Map<String, Value>;

pub struct SessionHooks;

impl SessionHooks {
    fn object<'a>(parent: &'a mut Map<String, Value>, key: &str) -> &'a mut Map<String, Value> {
        let slot = parent.entry(key).or_insert_with(|| json!({}));
        if !slot.is_object() {
            *slot = json!({});
        }
        match slot {
            Value::Object(map) => map,
            _ => unreachable!(),
        }
    }

    fn names(hook: &Value, scripts: &[&str]) -> bool {
        let command = hook["command"].as_str().unwrap_or("");
        scripts.iter().any(|s| command.contains(s))
    }

    fn put(
        hooks: &mut Hooks,
        event: &str,
        matcher: Option<&str>,
        scripts: &[&str],
        command: &str,
        timeout: u64,
    ) {
        let entries = hooks.entry(event).or_insert_with(|| json!([]));
        if !entries.is_array() {
            *entries = json!([]);
        }
        let Some(entries) = entries.as_array_mut() else {
            return;
        };
        for entry in entries.iter_mut() {
            let Some(mine) = entry["hooks"]
                .as_array_mut()
                .and_then(|list| list.iter_mut().find(|h| Self::names(h, scripts)))
            else {
                continue;
            };
            mine["type"] = json!("command");
            mine["command"] = json!(command);
            mine["timeout"] = json!(timeout);
            if let Some(matcher) = matcher {
                entry["matcher"] = json!(matcher);
            }
            return;
        }
        let mut entry =
            json!({"hooks": [{"type": "command", "command": command, "timeout": timeout}]});
        if let Some(matcher) = matcher {
            entry["matcher"] = json!(matcher);
        }
        entries.push(entry);
    }

    fn put_flat(hooks: &mut Hooks, event: &str, scripts: &[&str], command: &str, timeout: u64) {
        let entries = hooks.entry(event).or_insert_with(|| json!([]));
        if !entries.is_array() {
            *entries = json!([]);
        }
        let Some(entries) = entries.as_array_mut() else {
            return;
        };
        entries.retain(|e| {
            e["hooks"]
                .as_array()
                .is_none_or(|list| !list.iter().any(|h| Self::names(h, scripts)))
        });
        if let Some(mine) = entries.iter_mut().find(|h| Self::names(h, scripts)) {
            mine["type"] = json!("command");
            mine["command"] = json!(command);
            mine["timeout"] = json!(timeout);
            return;
        }
        entries.push(json!({"type": "command", "command": command, "timeout": timeout}));
    }

    fn remove(hooks: &mut Hooks, event: &str, scripts: &[&str]) {
        let mut entries = hooks
            .get(event)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for entry in &mut entries {
            let kept: Vec<Value> = entry["hooks"]
                .as_array()
                .map(|l| {
                    l.iter()
                        .filter(|h| !Self::names(h, scripts))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            entry["hooks"] = Value::Array(kept);
        }
        entries.retain(|e| e["hooks"].as_array().is_some_and(|l| !l.is_empty()));
        hooks.insert(event.into(), Value::Array(entries));
    }

    pub fn merge(settings: &mut Value, tools: &str) {
        if !settings.is_object() {
            *settings = json!({});
        }
        let Some(root) = settings.as_object_mut() else {
            return;
        };
        let beside = format!("{tools}/board-window/target/release");
        let hooks = Self::object(root, "hooks");
        Self::remove(hooks, "SessionStart", &["mode/watch-check.sh"]);
        Self::put(
            hooks,
            "PreToolUse",
            Some("Workflow"),
            &[
                "usage/usage.py --gate",
                "run-queue.sh usage --gate",
                "prw-dev run usage --gate",
            ],
            &format!("{beside}/prw-dev run usage --gate"),
            120,
        );
        Self::put(
            hooks,
            "PreToolUse",
            Some("Bash|Glob|Edit|Write|Agent|SendMessage"),
            &["dev-guard"],
            &format!("{beside}/dev-guard"),
            10,
        );
        Self::put(
            hooks,
            "UserPromptSubmit",
            None,
            &[
                "hooks/session-size-reminder.py",
                "run-queue.sh session-size-reminder",
                "prw-dev run session-size-reminder",
            ],
            &format!("{beside}/prw-dev run session-size-reminder"),
            10,
        );
        Self::put(
            hooks,
            "UserPromptSubmit",
            None,
            &["prw-dev run chat-room"],
            &format!("{beside}/prw-dev run chat-room"),
            20,
        );
        Self::remove(
            hooks,
            "UserPromptSubmit",
            &["Topic check", "prw-dev topics check"],
        );
        Self::remove(
            hooks,
            "UserPromptSubmit",
            &["board-window topics prompt", "prw-dev topics prompt"],
        );
        let start = [
            "hooks/resume-after-clear.py",
            "run-queue.sh resume-after-clear",
            "board-window topics start",
            "prw-dev topics start",
        ];
        Self::put(
            hooks,
            "SessionStart",
            Some("startup|clear"),
            &start,
            &format!("{beside}/prw-dev topics start {tools}"),
            10,
        );
        Self::remove(
            hooks,
            "Stop",
            &["board-window settle stop", "prw-dev settle stop"],
        );
        Self::remove(hooks, "Stop", &["dev-open-question", "dev-settle-due"]);
        Self::put(
            hooks,
            "Stop",
            None,
            &["dev-live-state"],
            &format!("{beside}/dev-live-state"),
            10,
        );
        Self::put(
            hooks,
            "Stop",
            None,
            &["prw-dev run reply-check"],
            &format!("{beside}/prw-dev run reply-check"),
            10,
        );
        Self::put(
            hooks,
            "SubagentStop",
            None,
            &["target-sweep drop"],
            &format!("{beside}/prw-dev run target-sweep drop --hook"),
            60,
        );
        Self::put(
            hooks,
            "SubagentStop",
            None,
            &["prw-dev run agent-span"],
            &format!("{beside}/prw-dev run agent-span"),
            10,
        );
        Self::object(root, "extraKnownMarketplaces").insert(
            "pr-watch-tools".into(),
            json!({"source": {"source": "directory", "path": tools}}),
        );
        Self::object(root, "enabledPlugins")
            .insert("settle-mod@pr-watch-tools".into(), json!(true));
        let permissions = Self::object(root, "permissions");
        let allow = permissions.entry("allow").or_insert_with(|| json!([]));
        if !allow.is_array() {
            *allow = json!([]);
        }
        if let Some(allow) = allow.as_array_mut() {
            for rule in [
                format!("Edit({tools}/**)"),
                format!("Bash({beside}/prw-dev:*)"),
            ] {
                if !allow.contains(&json!(rule)) {
                    allow.push(json!(rule));
                }
            }
        }
    }

    pub fn merge_agy(settings: &mut Value, tools: &str) {
        if !settings.is_object() {
            *settings = json!({});
        }
        let Some(root) = settings.as_object_mut() else {
            return;
        };
        let beside = format!("{tools}/board-window/target/release");
        let hooks = Self::object(root, "hooks");
        Self::put(
            hooks,
            "PreToolUse",
            Some("run_command|find_by_name|edit_file|write_file|invoke_subagent|send_message"),
            &["dev-guard"],
            &format!("{beside}/dev-guard"),
            10,
        );
        Self::put_flat(
            hooks,
            "PreInvocation",
            &["prw-dev run session-size-reminder"],
            &format!("{beside}/prw-dev run session-size-reminder"),
            10,
        );
        Self::put_flat(
            hooks,
            "PreInvocation",
            &["prw-dev run chat-room"],
            &format!("{beside}/prw-dev run chat-room"),
            20,
        );
        Self::put_flat(
            hooks,
            "SessionStart",
            &["prw-dev topics start"],
            &format!("{beside}/prw-dev topics start {tools}"),
            10,
        );
        Self::put_flat(
            hooks,
            "Stop",
            &["dev-live-state"],
            &format!("{beside}/dev-live-state"),
            10,
        );
        Self::put_flat(
            hooks,
            "Stop",
            &["prw-dev run reply-check"],
            &format!("{beside}/prw-dev run reply-check"),
            10,
        );
    }

    fn drop_watch(s: &mut Setup) {
        let mode = s.repo.join(".claude/skills/mode");
        let mut changed = false;
        for script in ["watch.sh", "watch-check.sh"] {
            changed |= fs::remove_file(mode.join(script)).is_ok();
        }
        let skill = mode.join("SKILL.md");
        if let Ok(text) = fs::read_to_string(&skill) {
            let plain = unwatched(&text);
            if plain != text && fs::write(&skill, plain).is_ok() {
                changed = true;
            }
        }
        if changed {
            s.say("removed: the dev watch");
        }
    }

    fn write_merged(
        s: &mut Setup,
        file: &std::path::Path,
        merge: fn(&mut Value, &str),
        what: &str,
    ) {
        if let Some(parent) = file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut settings: Value = fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}));
        let before = settings.clone();
        merge(&mut settings, &s.t.to_string_lossy());
        if settings == before {
            s.say(format!("{what}: there"));
            return;
        }
        let tmp = file.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(&settings).unwrap_or_default() + "\n";
        if fs::write(&tmp, text)
            .and_then(|()| fs::rename(&tmp, file))
            .is_err()
        {
            s.say(format!("not written to {}", file.display()));
            return;
        }
        s.say(format!("{what}: written"));
    }

    pub fn ensure(s: &mut Setup) {
        let file = s.repo.join(".claude/settings.local.json");
        println!("Hooks of the dev session, in {}", file.display());
        let _ = fs::create_dir_all(s.repo.join(".claude"));
        Self::drop_watch(s);
        let mut settings: Value = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}));
        let before = settings.clone();
        Self::merge(&mut settings, &s.t.to_string_lossy());
        if settings == before {
            s.say("there");
        } else {
            let tmp = file.with_extension("json.tmp");
            let text = serde_json::to_string_pretty(&settings).unwrap_or_default() + "\n";
            if fs::write(&tmp, text)
                .and_then(|()| fs::rename(&tmp, &file))
                .is_err()
            {
                s.say(format!("not written to {}", file.display()));
            } else {
                s.say("written: the usage gate, the dev guard, the session size reminder, the chat's room, the open topics at a new chat and after /clear, the settle mod, the runner's commands allowed");
            }
        }
        let agy_file = s.repo.join(".agents/hooks.json");
        super::exclude::Exclude::add(&s.repo, "/.agents/hooks.json");
        Self::write_merged(s, &agy_file, Self::merge_agy, "agy hooks");
    }
}

fn numbered(line: &str) -> bool {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && line[digits..].starts_with(". ")
}

fn without_watch_items(text: &str) -> String {
    let mut blocks: Vec<Vec<&str>> = vec![];
    for line in text.lines() {
        let goes_on = line.starts_with("   ") && blocks.last().is_some_and(|b| numbered(b[0]));
        match blocks.last_mut() {
            Some(last) if goes_on => last.push(line),
            _ => blocks.push(vec![line]),
        }
    }
    let mut next = 0;
    let mut out: Vec<String> = vec![];
    for block in blocks {
        if numbered(block[0]) {
            if block.iter().any(|l| l.contains("watch.sh")) {
                continue;
            }
            next += 1;
            let digits = block[0].chars().take_while(char::is_ascii_digit).count();
            out.push(format!("{next}{}", &block[0][digits..]));
            out.extend(block[1..].iter().map(ToString::to_string));
        } else {
            out.extend(block.iter().map(ToString::to_string));
        }
    }
    out.join("\n") + "\n"
}

pub fn unwatched(text: &str) -> String {
    let text = text
        .replace("Prompt (on a watch.sh exit only)", "What the chat does")
        .replace(" The watch below.", "")
        .replace(" No cron for the watch.", "")
        .replace("the mode and the task id", "the mode");
    let text = without_watch_items(&text);
    let kept: Vec<&str> = text
        .split("\n\n")
        .filter(|p| {
            !(p.contains("watch.sh") || p.contains("watch-check.sh") || p.starts_with("The watch"))
        })
        .collect();
    kept.join("\n\n")
}

#[cfg(test)]
#[path = "tests/hooks.rs"]
mod tests;
