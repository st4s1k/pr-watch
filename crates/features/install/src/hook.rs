//! "Show waiting PRs when you start Claude": one hook entry per event in `~/.claude/settings.json`, added after a
//! backup or taken out again; the rest of the file stays as it was. The hook finds the repo by the session folder's
//! git origin, so nothing is written in a repo.
use std::path::{Path, PathBuf};

use prw_core::claude::{self, ClaudeSettings};
use prw_core::computer::Computer;
use prw_core::statedir::StateDir;

use crate::HookError;
use serde_json::{json, Value};

/// The events whose hook this is: a session's start, and each prompt (its PR's findings, once).
const EVENTS: [&str; 2] = ["SessionStart", "UserPromptSubmit"];
const MARK: &str = "session-start";

/// What `add` or `remove` did.
pub struct Done {
    pub status: String,
    pub path: PathBuf,
    pub backup: Option<PathBuf>,
}

/// The waiting-PRs hook of one state folder.
pub struct Hook<'a> {
    pub state_dir: &'a StateDir,
}

impl<'a> Hook<'a> {
    pub fn new(state_dir: &'a StateDir) -> Hook<'a> {
        Hook { state_dir }
    }

    /// True when `state_dir` is the user's own `~/.pr-watch`.
    fn is_own(&self) -> bool {
        Computer::user_dir()
            .map(|dir| dir.join(StateDir::FOLDER))
            .as_deref()
            == Some(self.state_dir)
    }

    /// True for a settings file inside a temp folder: a test's or an agent's own copy, never the user's.
    fn in_temp(path: &Path) -> bool {
        let mut roots = vec![
            std::env::temp_dir(),
            PathBuf::from("/tmp"),
            PathBuf::from("/private/tmp"),
        ];
        roots.extend(
            roots
                .iter()
                .filter_map(|root| root.canonicalize().ok())
                .collect::<Vec<_>>(),
        );
        roots.iter().any(|root| path.starts_with(root))
    }

    /// The user's real settings file is written only for the user's own state folder.
    fn guard(&self, path: &Path) -> Result<(), HookError> {
        if self.is_own() || Hook::in_temp(path) {
            Ok(())
        } else {
            Err(HookError::NotYours(self.state_dir.to_path_buf()))
        }
    }

    fn command(&self) -> Result<String, HookError> {
        let exe = std::env::current_exe().map_err(HookError::OwnPlace)?;
        let folder = if self.is_own() {
            String::new()
        } else {
            format!(" --state-dir \"{}\"", self.state_dir.display())
        };
        Ok(format!(
            "\"{}\" {MARK} --watched-only{folder}",
            exe.display()
        ))
    }

    /// True for a hook entry PR Watch wrote (this prw, an older path, or the old script).
    fn ours(hook: &Value) -> bool {
        let line = hook["command"].as_str().unwrap_or("").to_lowercase();
        line.contains(MARK)
            && (line.contains("prw") || line.contains("pr-watch") || line.contains("pr watch"))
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

    /// Take our entries out of `settings`, and the groups and lists that leaves empty.
    fn drop_ours(settings: &mut Value) {
        for event in EVENTS {
            let Some(groups) = settings["hooks"][event].as_array_mut() else {
                continue;
            };
            for group in groups.iter_mut() {
                if let Some(inner) = group["hooks"].as_array_mut() {
                    inner.retain(|hook| !Hook::ours(hook));
                }
            }
            groups.retain(|group| {
                group["hooks"]
                    .as_array()
                    .is_none_or(|inner| !inner.is_empty())
            });
            if groups.is_empty() {
                if let Some(hooks) = settings["hooks"].as_object_mut() {
                    hooks.remove(event);
                }
            }
        }
        if settings["hooks"]
            .as_object()
            .is_some_and(|hooks| hooks.is_empty())
        {
            settings.as_object_mut().map(|map| map.remove("hooks"));
        }
    }

    /// True while our hook is in Claude's settings.
    pub fn on() -> bool {
        claude::settings_path()
            .and_then(|path| claude::read_settings(&path).ok())
            .is_some_and(|settings| {
                EVENTS
                    .iter()
                    .any(|event| !Hook::found(&settings, event).is_empty())
            })
    }

    /// Put the hook in (`remove` false) or take it out. Status: added, present, removed, absent, would add, would
    /// remove; Err says why the file was left alone.
    pub fn change(&self, remove: bool, dry: bool) -> Result<Done, HookError> {
        let path = claude::settings_path().ok_or(HookError::NoHome)?;
        self.guard(&path)?;
        let mut settings = claude::read_settings(&path)?;
        let shaped = settings["hooks"].is_null()
            || settings["hooks"].as_object().is_some_and(|hooks| {
                EVENTS
                    .iter()
                    .all(|event| hooks.get(*event).is_none_or(Value::is_array))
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
            if mine.iter().all(Vec::is_empty) {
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
                    list.push(json!({"hooks": [{"type": "command", "command": wanted}]}))
                });
            }
        }
        let backup = ClaudeSettings::new(self.state_dir).write(&path, &settings)?;
        Ok(done(if remove { "removed" } else { "added" }, backup))
    }

    /// At the start of `prw serve`: put the hook in line with `session_list`, for the user's own state folder only.
    /// The line to log when it changed the file, none when it was right.
    pub fn sync(&self, session_list: bool) -> Option<&'static str> {
        if !self.is_own() {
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
