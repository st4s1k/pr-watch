use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

#[derive(Clone)]
pub struct Config {
    pub tickets_dir: PathBuf,
    pub jira_site: String,
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from)
}

impl Config {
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

    pub fn load() -> Config {
        Config::read(&home())
    }
}

#[cfg(test)]
#[path = "tests/config.rs"]
mod tests;
