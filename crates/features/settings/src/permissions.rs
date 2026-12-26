use prw_core::claude::{self, ClaudeSettings};
use prw_core::session::{start, Tool};
use prw_types::hostpath::HostPath;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

struct AddResult {
    ok: bool,
    status: String,
    path: Option<String>,
    backup: Option<String>,
    message: Option<String>,
}

pub struct Permissions;

impl Permissions {
    pub fn rules_as_json() -> Vec<String> {
        Self::rules()
            .into_iter()
            .map(|rule| Self::as_json(&rule))
            .collect()
    }

    fn as_json(rule: &str) -> String {
        Value::from(rule).to_string()
    }

    fn read_subcommands(tool: Tool) -> &'static [&'static str] {
        match tool {
            Tool::PrWatch => &["read", "config", "writing"],
            Tool::TicketWorkflow => &["read", "cards", "status", "tickets", "config", "writing"],
        }
    }

    pub fn is_legacy_wildcard(rule: &str) -> bool {
        rule.strip_prefix("Bash(")
            .and_then(|rest| rest.strip_suffix(":*)"))
            .is_some_and(Tool::is_own_program)
    }

    pub fn rules() -> Vec<String> {
        [Tool::PrWatch, Tool::TicketWorkflow]
            .into_iter()
            .filter_map(|tool| start::tool(tool).ok().map(|program| (tool, program)))
            .flat_map(|(tool, program)| {
                let exe = program.to_string_lossy().into_owned();
                Self::read_subcommands(tool)
                    .iter()
                    .map(move |sub| format!("Bash({exe} {sub}:*)"))
            })
            .collect()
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

    fn apply(state_dir: &StateDir) -> AddResult {
        let wanted = Self::rules();
        let Some(path) = claude::settings_path() else {
            return AddResult {
                ok: false,
                status: "failed: no home folder".into(),
                path: None,
                backup: None,
                message: Some("Not added: no home folder".into()),
            };
        };
        let short_path = HostPath::short_home(&path);
        let fail = |why: String| AddResult {
            ok: false,
            status: format!("failed: {why}"),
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
        let before_len = allow.as_array().map_or(0, Vec::len);
        if let Some(list) = allow.as_array_mut() {
            list.retain(|rule| !rule.as_str().is_some_and(Self::is_legacy_wildcard));
        }
        let stripped = before_len - allow.as_array().map_or(0, Vec::len);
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
        if added.is_empty() && stripped == 0 {
            return AddResult {
                ok: true,
                status: "present".into(),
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
            Ok(backup) => backup.map(|b| HostPath::short_home(&b)),
            Err(why) => return fail(why.to_string()),
        };
        AddResult {
            ok: true,
            status: "added".into(),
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
}

#[cfg(test)]
#[path = "tests/permissions.rs"]
mod tests;
