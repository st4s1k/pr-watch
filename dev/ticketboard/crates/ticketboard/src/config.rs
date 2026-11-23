//! The board's own settings: `~/.config/ticketboard/config.json`, with `tickets_dir` (default `~/tickets`) and `jira_site`
//! (used when the Jira credentials name none). The board reads no other tool's config.
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

#[derive(Clone)]
pub struct Config {
    pub tickets_dir: PathBuf,
    pub jira_site: String,
}

/// The home folder of the user: `$HOME`.
pub fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from)
}

impl Config {
    /// The config of the user in `home`: a missing or broken file, or a missing key, gives the defaults. A `tickets_dir`
    /// that starts with `~/` is below `home`.
    pub fn read(home: &Path) -> Config {
        let file = home.join(".config/ticketboard/config.json");
        let said: Value = fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let dir = said["tickets_dir"].as_str().filter(|dir| !dir.is_empty());
        let tickets_dir = match dir {
            Some(dir) => dir
                .strip_prefix("~/")
                .map_or_else(|| PathBuf::from(dir), |below| home.join(below)),
            None => home.join("tickets"),
        };
        let site = said["jira_site"].as_str().unwrap_or_default();
        Config {
            tickets_dir,
            jira_site: site.trim().trim_end_matches('/').to_string(),
        }
    }

    /// The config of `$HOME`.
    pub fn load() -> Config {
        Config::read(&home())
    }
}

#[cfg(test)]
#[path = "tests/config.rs"]
mod tests;
