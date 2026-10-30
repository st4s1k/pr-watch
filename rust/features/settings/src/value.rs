//! `prw config <key>`: one value of config.json as the app reads it (defaults filled in, paths with `~` expanded), in
//! place of the skills' config.sh. A list of text prints one per line; `services` prints the watched repos' names.
use std::path::Path;

use prw_core::paths;
use serde_json::Value;

use crate::defaults::expanded;
use crate::file::{expand, moved, read_raw};

/// The install's folder (the one holding `dashboard/`), found from where prw runs.
fn repo_dir() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors()
        .find(|folder| folder.join("dashboard").join("index.html").is_file())
        .map(|folder| folder.to_string_lossy().into_owned())
}

/// What `prw config <key>` prints; Err says why there is nothing to print.
pub fn get(state_dir: &Path, key: &str) -> Result<String, String> {
    let raw = read_raw(state_dir)?
        .ok_or_else(|| format!("no config at {}", paths::config(state_dir).display()))?;
    let config = expanded(&moved(&raw));
    if key == "services" {
        return Ok(config["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|repo| repo["repo"].as_str())
            .map(|repo| format!("{}\n", repo.rsplit('/').next().unwrap_or("")))
            .collect());
    }
    let value = match key {
        "state_dir" => Value::String(state_dir.to_string_lossy().into_owned()),
        "repo_dir" => Value::String(repo_dir().ok_or("the install's folder is not found")?),
        "tickets_dir" => Value::String(
            expand(config["tickets_dir"].as_str().unwrap_or(""))
                .to_string_lossy()
                .into_owned(),
        ),
        "reference_repos" => Value::Array(
            config["reference_repos"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|p| Value::String(expand(p).to_string_lossy().into_owned()))
                .collect(),
        ),
        other => config
            .get(other)
            .cloned()
            .ok_or_else(|| format!("no such setting: {other}"))?,
    };
    Ok(match &value {
        Value::Array(list) if list.iter().all(Value::is_string) => list
            .iter()
            .filter_map(Value::as_str)
            .map(|item| format!("{item}\n"))
            .collect(),
        Value::String(text) => format!("{text}\n"),
        other => format!("{other}\n"),
    })
}
