//! The settings prw reads from `config.json` (the same file and keys the page saves). It never writes them.
use std::fs;
use std::path::Path;

use crate::paths;

const KEEP_LOGS_DAYS: u32 = 7;

/// One repo of the config's `repos`: `repo` is `owner/name`, `name` its short name, `host` the GitHub host.
#[derive(Clone, Debug)]
pub struct Repo {
    pub repo: String,
    pub name: String,
    pub host: String,
    pub me: String,
}

/// The repos prw watches and who you are on each (the repo's own `me`, else the config's), read only.
pub fn watched(state_dir: &Path) -> Vec<Repo> {
    let config: serde_json::Value = fs::read_to_string(paths::config(state_dir))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let text = |value: &serde_json::Value, key: &str| value[key].as_str().unwrap_or("").to_string();
    let (me, host) = (text(&config, "me"), text(&config, "github_host"));
    config["repos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| {
            entry["repo"]
                .as_str()
                .is_some_and(|repo| repo.contains('/'))
        })
        .map(|entry| {
            let repo = text(entry, "repo");
            let name = Some(text(entry, "name")).filter(|name| !name.is_empty());
            Repo {
                name: name.unwrap_or_else(|| repo.rsplit('/').next().unwrap_or("").to_string()),
                host: Some(text(entry, "host"))
                    .filter(|h| !h.is_empty())
                    .unwrap_or_else(|| host.clone()),
                me: Some(text(entry, "me"))
                    .filter(|m| !m.is_empty())
                    .unwrap_or_else(|| me.clone()),
                repo,
            }
        })
        .collect()
}

/// "Keep logs for N days": `keep_logs_days` (1 to 90), 7 when the file or the key is not there or not in range.
pub fn keep_logs_days(state_dir: &Path) -> u32 {
    fs::read_to_string(paths::config(state_dir))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|config| config.get("keep_logs_days")?.as_u64())
        .and_then(|days| u32::try_from(days).ok())
        .filter(|days| (1..=90).contains(days))
        .unwrap_or(KEEP_LOGS_DAYS)
}
