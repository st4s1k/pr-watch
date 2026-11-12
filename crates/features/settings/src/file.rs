//! config.json read as it is saved: where it is, whether it reads, and the older shapes moved to the new ones.
use std::fs;
use std::path::PathBuf;

use prw_core::home;
use prw_core::statedir::StateDir;
use serde_json::{json, Value};

/// config.json as saved: Err says why it does not read (a file that is not there is `Ok(None)`).
pub fn read_raw(state_dir: &StateDir) -> Result<Option<Value>, String> {
    let text = match fs::read_to_string(state_dir.config()) {
        Ok(text) => text,
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(why) => return Err(format!("config.json cannot be read: {why}")),
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(raw) if raw.is_object() => Ok(Some(raw)),
        Ok(_) => Err("config.json is not a JSON object".into()),
        Err(why) => Err(format!(
            "config.json does not parse: line {}: {why}",
            why.line()
        )),
    }
}

/// What keeps config.json from being read, in one line; None when it reads or is not there yet.
pub fn broken(state_dir: &StateDir) -> Option<String> {
    read_raw(state_dir).err()
}

/// A path as typed, with `~` for your home folder.
pub fn expand(path: &str) -> PathBuf {
    match (
        path.strip_prefix("~/").or((path == "~").then_some("")),
        home::user_dir(),
    ) {
        (Some(rest), Some(dir)) => dir.join(rest),
        _ => PathBuf::from(path),
    }
}

/// A raw config with each older shape in the new one: a boolean of the old switches becomes `{"on": it}`, auto_review's
/// `enabled` becomes `on` (an `on` already there wins), the working hours of `auto_review.hours` move to
/// `working_hours`.
pub fn moved(raw: &Value) -> Value {
    let mut found = raw.clone();
    let Some(map) = found.as_object_mut() else {
        return found;
    };
    for key in [
        "notifications",
        "auto_approve",
        "suggest_conflicts",
        "investigate_checks",
    ] {
        if let Some(on) = map.get(key).and_then(Value::as_bool) {
            map.insert(key.into(), json!({"on": on}));
        }
    }
    if let Some(review) = map.get_mut("auto_review").and_then(Value::as_object_mut) {
        if let Some(enabled) = review.remove("enabled") {
            review.entry("on").or_insert(enabled);
        }
    }
    let hours = hours_of(raw);
    if !hours.as_object().is_none_or(serde_json::Map::is_empty) {
        let mut hours = hours.clone();
        hours["on"] = json!(hours_on(raw));
        if let Some(review) = map.get_mut("auto_review").and_then(Value::as_object_mut) {
            review.remove("hours");
        }
        map.insert("working_hours".into(), hours);
    }
    found
}

/// The working hours as saved: `working_hours`, or from a config before it `auto_review.hours`; `{}` for none.
pub fn hours_of(raw: &Value) -> Value {
    [&raw["working_hours"], &raw["auto_review"]["hours"]]
        .into_iter()
        .find(|hours| hours.as_object().is_some_and(|map| !map.is_empty()))
        .cloned()
        .unwrap_or_else(|| json!({}))
}

/// Whether the working hours are on: their `on` as saved; without one, on when times are saved, else off.
pub fn hours_on(raw: &Value) -> bool {
    let hours = hours_of(raw);
    hours["on"].as_bool().unwrap_or_else(|| {
        ["from", "to"].iter().any(|end| {
            hours[end]
                .as_str()
                .is_some_and(|text| !text.trim().is_empty())
        })
    })
}
