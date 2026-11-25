// The part `hooks`: the dev session's hooks in the clone's .claude/settings.local.json. A hook of ours already there (its
// Python file before the dev side was TypeScript, 2026-10-23, or from another folder) is replaced in its place, none is
// doubled, a hook of yours is kept; the runner's commands are allowed once; run again, it changes nothing and says so.
use super::Setup;
use serde_json::{json, Map, Value};
use std::fs;

type Hooks = Map<String, Value>;

/// The dev session's hooks, as one type
pub struct SessionHooks;

impl SessionHooks {
    /// The object under `key`, made when it is not one
    fn object<'a>(parent: &'a mut Map<String, Value>, key: &str) -> &'a mut Map<String, Value> {
        let slot = parent.entry(key).or_insert_with(|| json!({}));
        if !slot.is_object() {
            *slot = json!({});
        }
        slot.as_object_mut().expect("an object")
    }

    /// Whether the hook's command names one of the scripts
    fn names(hook: &Value, scripts: &[&str]) -> bool {
        let command = hook["command"].as_str().unwrap_or("");
        scripts.iter().any(|s| command.contains(s))
    }

    /// One hook of ours: a hook naming one of the scripts is replaced, none is added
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
        let entries = entries.as_array_mut().expect("an array");
        for entry in entries.iter_mut() {
            let Some(mine) = entry["hooks"]
                .as_array_mut()
                .and_then(|list| list.iter_mut().find(|h| Self::names(h, scripts)))
            else {
                continue;
            };
            mine["type"] = json!("command"); // its other keys stay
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

    /// A hook of ours naming one of the scripts is removed, and its entry once empty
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

    /// The settings with our hooks, the settle mod and the runner's commands in them
    pub fn merge(settings: &mut Value, tools: &str) {
        if !settings.is_object() {
            *settings = json!({});
        }
        let root = settings.as_object_mut().expect("an object");
        let beside = format!("{tools}/board-window/target/release");
        let hooks = Self::object(root, "hooks");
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
            Some("Bash|Glob|Edit|Write|Agent|AskUserQuestion|SendMessage"),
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
        ); // over the 15 s live fetch: a slow answer still refreshes the reading
        Self::remove(
            hooks,
            "UserPromptSubmit",
            &["Topic check", "prw-dev topics check"],
        ); // hooks only stop damage (2026-11-19)
        Self::remove(
            hooks,
            "UserPromptSubmit",
            &["board-window topics prompt", "prw-dev topics prompt"],
        ); // a prompt never renames the chat (2026-11-06)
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
        ); // the settle mod runs it now
        Self::remove(hooks, "Stop", &["dev-open-question", "dev-settle-due"]); // hooks only stop damage (2026-11-19)
        Self::put(
            hooks,
            "Stop",
            None,
            &["dev-live-state"],
            &format!("{beside}/dev-live-state"),
            10,
        ); // a press told with no live read (livestate.rs)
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
        ); // an agent worktree's target/
        Self::object(root, "extraKnownMarketplaces").insert(
            "pr-watch-tools".into(),
            json!({"source": {"source": "directory", "path": tools}}),
        );
        Self::object(root, "enabledPlugins")
            .insert("settle-mod@pr-watch-tools".into(), json!(true)); // the settle mod, in this clone only
        let permissions = Self::object(root, "permissions");
        let allow = permissions.entry("allow").or_insert_with(|| json!([]));
        if !allow.is_array() {
            *allow = json!([]);
        }
        let allow = allow.as_array_mut().expect("an array");
        for rule in [
            format!("Edit({tools}/**)"),
            format!("Bash({beside}/prw-dev:*)"),
        ] {
            if !allow.contains(&json!(rule)) {
                allow.push(json!(rule));
            }
        }
    }

    pub fn ensure(s: &mut Setup) {
        let file = s.repo.join(".claude/settings.local.json");
        println!("Hooks of the dev session, in {}", file.display());
        let _ = fs::create_dir_all(s.repo.join(".claude"));
        let mut settings: Value = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}));
        let before = settings.clone();
        Self::merge(&mut settings, &s.t.to_string_lossy());
        if settings == before {
            s.say("there");
            return;
        }
        let tmp = file.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(&settings).unwrap_or_default() + "\n";
        if fs::write(&tmp, text)
            .and_then(|()| fs::rename(&tmp, &file))
            .is_err()
        {
            s.say(format!("not written to {}", file.display()));
            return;
        }
        s.say("written: the usage gate, the dev guard, the session size reminder, the chat's room, the open topics at a new chat and after /clear, the settle mod, the runner's commands allowed");
    }
}
