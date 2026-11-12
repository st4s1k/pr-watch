//! `prw jira description <KEY> get|put <file> [--dry-run]`: the description as ADF JSON. `get` doubles as the backup.
use std::fs;

use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Args, Reply};
use serde_json::{json, Value};

use crate::{failure, open};

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

pub fn get(state_dir: &StateDir, key: &str, file: &str) -> Reply {
    let jira = open(state_dir)?;
    let issue = jira
        .get(&format!("/rest/api/3/issue/{key}?fields=description"))
        .map_err(failure)?;
    fs::write(file, pretty(&issue["fields"]["description"]))
        .map_err(|why| usage(format!("{file}: {why}")))?;
    Ok(format!("saved {key} description to {file}\n"))
}

pub fn put(state_dir: &StateDir, args: &Args, key: &str, file: &str) -> Reply {
    let text = fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?;
    let description: Value =
        serde_json::from_str(&text).map_err(|why| usage(format!("{file} is not JSON: {why}")))?;
    if description["type"] != "doc" {
        return Err(usage(format!(
            "{file} is not an ADF document (top-level type must be \"doc\")"
        )));
    }
    if args.has("--dry-run") {
        return Ok(format!("{}\n", pretty(&description)));
    }
    let jira = open(state_dir)?;
    jira.put(
        &format!("/rest/api/3/issue/{key}"),
        &json!({"fields": {"description": description}}),
    )
    .map_err(failure)?;
    Ok(format!("204 {}/browse/{key}\n", jira.site()))
}
