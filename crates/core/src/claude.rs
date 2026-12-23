use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::log::{self, OrLog};
use crate::ClaudeError;
use prw_types::clock;
use prw_types::computer::Computer;
use prw_types::statedir::StateDir;

const BACKUPS: &str = "backups";
const BACKUP_NAME: &str = "claude-settings-";
const BACKUP_KEPT_SECS: i64 = 7 * clock::DAY;

fn env_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
}

pub fn folder() -> Option<PathBuf> {
    env_dir().or_else(|| Computer::user_dir().map(|dir| dir.join(".claude")))
}

pub fn settings_path() -> Option<PathBuf> {
    folder().map(|dir| dir.join("settings.json"))
}

pub fn settings_path_in(home: &Path) -> PathBuf {
    env_dir()
        .unwrap_or_else(|| home.join(".claude"))
        .join("settings.json")
}

pub fn skills_folder() -> Option<PathBuf> {
    folder().map(|dir| dir.join("skills"))
}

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

pub struct ClaudeSettings<'a> {
    state: &'a StateDir,
}

impl<'a> ClaudeSettings<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    pub fn backup(&self, path: &Path) -> Result<Option<PathBuf>, ClaudeError> {
        if !path.exists() {
            return Ok(None);
        }
        let stamp = clock::file_stamp(clock::now());
        let folder = self.state.join(BACKUPS);
        let mut copy = folder.join(format!("{BACKUP_NAME}{stamp}.json"));
        let mut count = 1;
        while copy.exists() {
            count += 1;
            copy = folder.join(format!("{BACKUP_NAME}{stamp}-{count}.json"));
        }
        fs::create_dir_all(&folder)
            .and_then(|()| fs::copy(path, &copy).map(|_| ()))
            .map_err(ClaudeError::BackupNotKept)?;
        Ok(Some(copy))
    }

    fn backed_up_at(name: &str) -> Option<i64> {
        let rest = name.strip_prefix(BACKUP_NAME)?.strip_suffix(".json")?;
        let stamp = match rest.split_once('-') {
            Some((stamp, count)) => count.parse::<u32>().ok().map(|_| stamp)?,
            None => rest,
        };
        clock::parse_file_stamp(stamp)
    }

    fn old_backups(&self, now: i64) -> io::Result<Vec<PathBuf>> {
        let mut old = Vec::new();
        let entries = match fs::read_dir(self.state.join(BACKUPS)) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(old),
            read => read?,
        };
        for entry in entries {
            let entry = entry?;
            let made = Self::backed_up_at(&entry.file_name().to_string_lossy());
            if made.is_some_and(|made| now - made >= BACKUP_KEPT_SECS) {
                old.push(entry.path());
            }
        }
        Ok(old)
    }

    pub fn drop_old_backups(&self, now: i64) {
        match self.old_backups(now) {
            Ok(old) => old.iter().for_each(|path| match fs::remove_file(path) {
                Ok(()) => log::action(&format!("old backup {} deleted", path.display())),
                failed => failed.or_log("old backup"),
            }),
            unread => unread.or_log("old backups"),
        }
    }

    pub fn write(&self, path: &Path, settings: &Value) -> Result<Option<PathBuf>, ClaudeError> {
        let copy = self.backup(path)?;
        let real = prw_types::hostpath::HostPath::canonical_or(path);
        let text = serde_json::to_string_pretty(settings).map_err(|why| ClaudeError::Json {
            step: "settings are not written",
            why,
        })?;
        let written = crate::safefile::SafeFile::write_keeping_permissions(
            &real,
            format!("{text}\n").as_bytes(),
        );
        written.map_err(|why| ClaudeError::NotWritten {
            path: path.to_path_buf(),
            why,
        })?;
        Ok(copy)
    }
}

#[cfg(test)]
#[path = "tests/claude.rs"]
mod tests;
