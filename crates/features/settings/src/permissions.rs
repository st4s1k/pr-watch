use std::path::Path;

use prw_core::claude::{self, ClaudeSettings};
use prw_core::session::{start, Tool};
use prw_types::computer::Computer;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

pub struct Permissions;

impl Permissions {
    pub fn rules() -> Vec<String> {
        [Tool::PrWatch, Tool::TicketWorkflow]
            .into_iter()
            .filter_map(|tool| start::tool(tool).ok())
            .map(|program| format!("\"Bash({}:*)\"", program.to_string_lossy()))
            .collect()
    }

    fn short(path: &Path) -> String {
        match Computer::user_dir()
            .and_then(|dir| path.strip_prefix(dir).ok().map(Path::to_path_buf))
        {
            Some(rest) => format!("~/{}", rest.to_string_lossy().replace('\\', "/")),
            None => path.to_string_lossy().into_owned(),
        }
    }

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
