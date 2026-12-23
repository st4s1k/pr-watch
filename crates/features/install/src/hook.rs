use std::path::{Path, PathBuf};

use prw_core::claude::{self, ClaudeSettings};
use prw_core::session::{start, Tool};
use prw_types::statedir::StateDir;

use crate::defaultfolder::DefaultFolder;
use crate::HookError;
use serde_json::{json, Value};

const EVENTS: [&str; 2] = ["SessionStart", "UserPromptSubmit"];
const MARK: &str = "session-start";

pub struct Done {
    pub status: String,
    pub path: PathBuf,
    pub backup: Option<PathBuf>,
}

pub struct Hook<'a> {
    pub state_dir: &'a StateDir,
}

impl<'a> Hook<'a> {
    pub fn new(state_dir: &'a StateDir) -> Hook<'a> {
        Hook { state_dir }
    }

    fn in_temp(path: &Path) -> bool {
        let mut roots = vec![
            std::env::temp_dir(),
            PathBuf::from("/tmp"),
            PathBuf::from("/private/tmp"),
        ];
        roots.extend(
            roots
                .iter()
                .filter_map(|root| prw_types::hostpath::HostPath::canonical(root).ok())
                .collect::<Vec<_>>(),
        );
        roots.iter().any(|root| path.starts_with(root))
    }

    fn guard(&self, path: &Path) -> Result<(), HookError> {
        if DefaultFolder::is(self.state_dir) || Hook::in_temp(path) {
            Ok(())
        } else {
            Err(HookError::NotYours {
                settings: prw_types::hostpath::HostPath::short_home(path),
                state_dir: self.state_dir.to_path_buf(),
            })
        }
    }

    fn command(&self) -> Result<String, HookError> {
        let exe = start::tool(Tool::TicketWorkflow).map_err(HookError::OwnPlace)?;
        let folder = if DefaultFolder::is(self.state_dir) {
            String::new()
        } else {
            format!(" --state-dir \"{}\"", self.state_dir.display())
        };
        Ok(format!(
            "\"{}\" {MARK} --watched-only{folder}",
            exe.display()
        ))
    }

    fn ours(hook: &Value) -> bool {
        let line = hook["command"].as_str().unwrap_or("").to_lowercase();
        line.contains(MARK)
            && (line.contains("prw")
                || line.contains("pr-watch")
                || line.contains("pr watch")
                || line.contains("ticket-workflow"))
    }

    fn found(settings: &Value, event: &str) -> Vec<Value> {
        settings["hooks"][event]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|group| group["hooks"].as_array().cloned().unwrap_or_default())
            .filter(Hook::ours)
            .collect()
    }

    fn has_empty_entry(settings: &Value) -> bool {
        EVENTS
            .iter()
            .any(|event| settings["hooks"].get(event).is_some_and(Value::is_null))
    }

    fn drop_ours(settings: &mut Value) {
        for event in EVENTS {
            let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
                return;
            };
            if hooks.get(event).is_some_and(Value::is_null) {
                hooks.remove(event);
            }
            let Some(groups) = hooks.get_mut(event).and_then(Value::as_array_mut) else {
                continue;
            };
            for group in groups.iter_mut() {
                if let Some(inner) = group.get_mut("hooks").and_then(Value::as_array_mut) {
                    inner.retain(|hook| !Hook::ours(hook));
                }
            }
            groups.retain(|group| {
                group["hooks"]
                    .as_array()
                    .is_none_or(|inner| !inner.is_empty())
            });
            if groups.is_empty() {
                hooks.remove(event);
            }
        }
        if settings["hooks"]
            .as_object()
            .is_some_and(serde_json::Map::is_empty)
        {
            settings.as_object_mut().map(|map| map.remove("hooks"));
        }
    }

    pub fn on() -> bool {
        claude::settings_path()
            .and_then(|path| claude::read_settings(&path).ok())
            .is_some_and(|settings| {
                EVENTS
                    .iter()
                    .any(|event| !Hook::found(&settings, event).is_empty())
            })
    }

    pub fn change(&self, remove: bool, dry: bool) -> Result<Done, HookError> {
        let path = claude::settings_path().ok_or(HookError::NoHome)?;
        self.guard(&path)?;
        let mut settings = claude::read_settings(&path)?;
        let shaped = settings["hooks"].is_null()
            || settings["hooks"].as_object().is_some_and(|hooks| {
                EVENTS.iter().all(|event| {
                    hooks
                        .get(*event)
                        .is_none_or(|entry| entry.is_null() || entry.is_array())
                })
            });
        if !shaped {
            return Err(HookError::Misshaped(path));
        }
        let done = |status: &str, backup| Done {
            status: status.into(),
            path: path.clone(),
            backup,
        };
        let wanted = self.command()?;
        let mine: Vec<Vec<Value>> = EVENTS
            .iter()
            .map(|event| Hook::found(&settings, event))
            .collect();
        if remove {
            if mine.iter().all(Vec::is_empty) && !Hook::has_empty_entry(&settings) {
                return Ok(done("absent", None));
            }
            if dry {
                return Ok(done("would remove", None));
            }
            Hook::drop_ours(&mut settings);
        } else {
            if mine
                .iter()
                .all(|hooks| hooks.len() == 1 && hooks[0]["command"] == json!(wanted))
            {
                return Ok(done("present", None));
            }
            if dry {
                return Ok(done("would add", None));
            }
            Hook::drop_ours(&mut settings);
            for event in EVENTS {
                let groups = &mut settings["hooks"][event];
                if !groups.is_array() {
                    *groups = json!([]);
                }
                groups.as_array_mut().into_iter().for_each(|list| {
                    list.push(json!({"hooks": [{"type": "command", "command": wanted}]}));
                });
            }
        }
        let backup = ClaudeSettings::new(self.state_dir).write(&path, &settings)?;
        Ok(done(if remove { "removed" } else { "added" }, backup))
    }

    pub fn sync(&self, session_list: bool) -> Option<&'static str> {
        if !DefaultFolder::is(self.state_dir) {
            return None;
        }
        let status = self.change(!session_list, true).ok()?.status;
        if !matches!(status.as_str(), "would add" | "would remove") {
            return None;
        }
        self.change(!session_list, false).ok()?;
        Some(if session_list {
            "waiting-PRs hook added"
        } else {
            "waiting-PRs hook removed"
        })
    }
}

#[cfg(test)]
#[path = "tests/hook.rs"]
mod tests;
