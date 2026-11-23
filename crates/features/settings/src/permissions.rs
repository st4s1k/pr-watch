//! Claude Code's permission rules for prw's words: the rules a coding agent in auto mode needs to change PR Watch's
//! switches for you, and "Add them for me": into permissions.allow of ~/.claude/settings.json, after a backup.
use std::path::Path;

use prw_core::claude::{self, ClaudeSettings};
use prw_core::computer::Computer;
use prw_core::statedir::StateDir;
use serde_json::{json, Value};

/// The permission rules of Claude Code for prw's words.
pub struct Permissions;

impl Permissions {
    /// The rules, each as the line you paste (with its quotes).
    pub fn rules() -> Vec<String> {
        std::env::current_exe()
            .map(|exe| vec![format!("\"Bash({}:*)\"", exe.to_string_lossy())])
            .unwrap_or_default()
    }

    fn short(path: &Path) -> String {
        match Computer::user_dir()
            .and_then(|dir| path.strip_prefix(dir).ok().map(Path::to_path_buf))
        {
            Some(rest) => format!("~/{}", rest.to_string_lossy().replace('\\', "/")),
            None => path.to_string_lossy().into_owned(),
        }
    }

    /// What Add them for me tells of what `add` answered: where it went, or that it was there, or why it did not.
    pub fn said(done: &Value) -> String {
        let path = done["path"].as_str().unwrap_or("~/.claude/settings.json");
        let status = done["status"].as_str();
        if status == Some("present") {
            return "The rules are already there.".to_string();
        }
        if status != Some("added") {
            return done["message"].as_str().unwrap_or("Not added.").to_string();
        }
        if let Some(backup) = done["backup"].as_str() {
            format!("Added to {path}. The file before: {backup}.")
        } else {
            format!("Added to {path}.")
        }
    }

    /// POST /api/setup/rules: the rules in permissions.allow, keeping everything else in the file; a rule already there is
    /// not added twice. A file that is not JSON, or not shaped as Claude Code's settings, is left as it is.
    pub fn add(state_dir: &StateDir) -> Value {
        let wanted: Vec<String> = Self::rules()
            .iter()
            .map(|rule| rule.trim_matches('"').to_string())
            .collect();
        let Some(path) = claude::settings_path() else {
            return json!({"ok": false, "status": "failed: no home folder", "message": "Not added: no home folder"});
        };
        let fail = |why: String| json!({"ok": false, "status": format!("failed: {why}"), "path": Self::short(&path), "message": format!("Not added: {why}")});
        let mut settings = match claude::read_settings(&path) {
            Ok(settings) => settings,
            Err(why) => return fail(why.to_string()),
        };
        let shaped = settings.as_object().is_some_and(|map| {
            map.get("permissions").is_none_or(|p| {
                p.as_object()
                    .is_some_and(|p| p.get("allow").is_none_or(Value::is_array))
            })
        });
        if !shaped {
            return fail(format!(
                "{} has no settings object with a permissions.allow list",
                path.display()
            ));
        }
        let allow = &mut settings["permissions"]["allow"];
        if !allow.is_array() {
            *allow = json!([]);
        }
        let have: Vec<String> = allow
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|rule| rule.as_str().map(String::from))
            .collect();
        let added: Vec<&String> = wanted.iter().filter(|rule| !have.contains(rule)).collect();
        let present: Vec<&String> = wanted.iter().filter(|rule| have.contains(rule)).collect();
        if added.is_empty() {
            return json!({"ok": true, "status": "present", "added": [], "present": present, "path": Self::short(&path), "backup": null});
        }
        allow
            .as_array_mut()
            .into_iter()
            .for_each(|list| list.extend(added.iter().map(|rule| json!(rule))));
        let backup = match ClaudeSettings::new(state_dir).write(&path, &settings) {
            Ok(backup) => backup,
            Err(why) => return fail(why.to_string()),
        };
        json!({"ok": true, "status": "added", "added": added, "present": present, "path": Self::short(&path), "backup": backup.map(|b| Self::short(&b))})
    }
}

#[cfg(test)]
#[path = "tests/permissions.rs"]
mod tests;
