use std::path::Path;

use prw_core::claude::{self, ClaudeSettings};
use prw_core::session::{start, Tool};
use prw_types::computer::Computer;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

struct AddResult {
    ok: bool,
    status: String,
    added: Vec<String>,
    present: Vec<String>,
    path: Option<String>,
    backup: Option<String>,
    message: Option<String>,
}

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

    fn said_parts(status: &str, path: &str, backup: Option<&str>, message: &str) -> String {
        if status == "present" {
            return "The rules are already there.".to_string();
        }
        if status != "added" {
            return message.to_string();
        }
        match backup {
            Some(backup) => format!("Added to {path}. The file before: {backup}."),
            None => format!("Added to {path}."),
        }
    }

    pub fn said(done: &Value) -> String {
        Self::said_parts(
            done["status"].as_str().unwrap_or(""),
            done["path"].as_str().unwrap_or("~/.claude/settings.json"),
            done["backup"].as_str(),
            done["message"].as_str().unwrap_or("Not added."),
        )
    }

    fn apply(state_dir: &StateDir) -> AddResult {
        let wanted: Vec<String> = Self::rules()
            .iter()
            .map(|rule| rule.trim_matches('"').to_string())
            .collect();
        let Some(path) = claude::settings_path() else {
            return AddResult {
                ok: false,
                status: "failed: no home folder".into(),
                added: Vec::new(),
                present: Vec::new(),
                path: None,
                backup: None,
                message: Some("Not added: no home folder".into()),
            };
        };
        let short_path = Self::short(&path);
        let fail = |why: String| AddResult {
            ok: false,
            status: format!("failed: {why}"),
            added: Vec::new(),
            present: Vec::new(),
            path: Some(short_path.clone()),
            backup: None,
            message: Some(format!("Not added: {why}")),
        };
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
        let added: Vec<String> = wanted
            .iter()
            .filter(|rule| !have.contains(rule))
            .cloned()
            .collect();
        let present: Vec<String> = wanted
            .iter()
            .filter(|rule| have.contains(rule))
            .cloned()
            .collect();
        if added.is_empty() {
            return AddResult {
                ok: true,
                status: "present".into(),
                added,
                present,
                path: Some(short_path),
                backup: None,
                message: None,
            };
        }
        allow
            .as_array_mut()
            .into_iter()
            .for_each(|list| list.extend(added.iter().map(|rule| json!(rule))));
        let backup = match ClaudeSettings::new(state_dir).write(&path, &settings) {
            Ok(backup) => backup.map(|b| Self::short(&b)),
            Err(why) => return fail(why.to_string()),
        };
        AddResult {
            ok: true,
            status: "added".into(),
            added,
            present,
            path: Some(short_path),
            backup,
            message: None,
        }
    }

    pub fn add_typed(state_dir: &StateDir) -> Result<String, crate::Error> {
        let result = Self::apply(state_dir);
        let words = Self::said_parts(
            &result.status,
            result.path.as_deref().unwrap_or("~/.claude/settings.json"),
            result.backup.as_deref(),
            result.message.as_deref().unwrap_or("Not added."),
        );
        if result.ok {
            Ok(words)
        } else {
            Err(crate::Error::Refused(words))
        }
    }

    pub fn add(state_dir: &StateDir) -> Value {
        let result = Self::apply(state_dir);
        if !result.ok {
            let mut body = json!({
                "ok": false,
                "status": result.status,
                "message": result.message.unwrap_or_default(),
            });
            if let Some(path) = result.path {
                body["path"] = json!(path);
            }
            return body;
        }
        json!({
            "ok": true,
            "status": result.status,
            "added": result.added,
            "present": result.present,
            "path": result.path,
            "backup": result.backup,
        })
    }
}

#[cfg(test)]
#[path = "tests/permissions.rs"]
mod tests;
