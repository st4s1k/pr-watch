//! Claude Code's own files that PR Watch edits at your word: `~/.claude/settings.json` (the permission rules and the
//! waiting-PRs hook) and the skills folder. A settings file is changed whole at once after a copy of it in the state
//! folder's `backups/`, never next to it; a linked file (dotfiles) stays a link and keeps its mode.
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::computer::Computer;
use crate::statedir::StateDir;
use crate::{clock, ClaudeError};

/// `~/.claude`.
pub fn folder() -> Option<PathBuf> {
    Computer::user_dir().map(|dir| dir.join(".claude"))
}

/// `~/.claude/settings.json`.
pub fn settings_path() -> Option<PathBuf> {
    folder().map(|dir| dir.join("settings.json"))
}

/// `~/.claude/skills`.
pub fn skills_folder() -> Option<PathBuf> {
    folder().map(|dir| dir.join("skills"))
}

/// The settings as they are: `{}` when there is no file; why when it is not JSON, or not an object.
pub fn read_settings(path: &Path) -> Result<Value, ClaudeError> {
    let path_buf = || path.to_path_buf();
    match fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(settings) if settings.is_object() => Ok(settings),
            Ok(_) => Err(ClaudeError::NotSettings(path_buf())),
            Err(why) => Err(ClaudeError::NotValidJson {
                path: path_buf(),
                why,
            }),
        },
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(serde_json::json!({})),
        Err(why) => Err(ClaudeError::Unreadable {
            path: path_buf(),
            why,
        }),
    }
}

/// Claude Code's settings file, changed from one state folder: the backups are kept there.
pub struct ClaudeSettings<'a> {
    state: &'a StateDir,
}

impl<'a> ClaudeSettings<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    /// A copy of `path` in `<state>/backups/claude-settings-<stamp>.json`; None when there is no file yet.
    pub fn backup(&self, path: &Path) -> Result<Option<PathBuf>, ClaudeError> {
        if !path.exists() {
            return Ok(None);
        }
        let stamp = clock::stamp(clock::now()).replace([':', '-'], "");
        let folder = self.state.join("backups");
        let mut copy = folder.join(format!("claude-settings-{stamp}.json"));
        let mut count = 1;
        while copy.exists() {
            count += 1;
            copy = folder.join(format!("claude-settings-{stamp}-{count}.json"));
        }
        fs::create_dir_all(&folder)
            .and_then(|()| fs::copy(path, &copy).map(|_| ()))
            .map_err(ClaudeError::BackupNotKept)?;
        Ok(Some(copy))
    }

    /// Write `settings` to `path` whole at once, after the backup; the backup's path, None when there was no file.
    pub fn write(&self, path: &Path, settings: &Value) -> Result<Option<PathBuf>, ClaudeError> {
        let copy = self.backup(path)?;
        let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let text = serde_json::to_string_pretty(settings).map_err(|why| ClaudeError::Json {
            step: "settings are not written",
            why,
        })?;
        let temp = real.with_extension("json.tmp");
        let written = real
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&temp, format!("{text}\n")))
            .and_then(|()| {
                if let Ok(meta) = fs::metadata(&real) {
                    fs::set_permissions(&temp, meta.permissions())?;
                }
                fs::rename(&temp, &real)
            });
        written.map_err(|why| ClaudeError::NotWritten {
            path: path.to_path_buf(),
            why,
        })?;
        Ok(copy)
    }
}
