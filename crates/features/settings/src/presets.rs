//! Team presets: a team's repos with their switches, in one go. The built-in ones are `presets/default-presets.json`
//! (never written); yours are `<state folder>/presets.json`, with the built-in ones you hid. A file that is wrong is
//! reported and the other one still works.
use prw_core::statedir::StateDir;
use std::fs;
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::presetcheck::{problems, text};

pub use crate::presetchange::{delete, restore, save};

pub const LOCAL: &str = "presets.json";
const REPO_KEYS: [&str; 4] = ["repo", "name", "auto_review", "evidence"];

/// A preset of a file that passed `problems`, as the pages get it.
fn kept(preset: &Value, host: &Value) -> Value {
    let mut found = json!({"title": text(&preset["title"]), "host": if preset["host"].as_str().is_some_and(|h| !h.is_empty()) { preset["host"].clone() } else { host.clone() },
        "jira_team": preset["jira_team"].as_str().unwrap_or(""), "repos": []});
    for entry in preset["repos"].as_array().into_iter().flatten() {
        let mut item = Map::new();
        for key in REPO_KEYS {
            item.insert(
                key.into(),
                entry.get(key).cloned().unwrap_or_else(|| json!("")),
            );
        }
        if entry["host"].as_str().is_some_and(|h| !h.is_empty()) {
            item.insert("host".into(), entry["host"].clone());
        }
        if let Some(list) = found["repos"].as_array_mut() {
            list.push(Value::Object(item));
        }
    }
    for key in ["hours", "check_interval"] {
        if !preset[key].is_null() {
            found[key] = preset[key].clone();
        }
    }
    for key in ["groups", "rules"] {
        if crate::defaults::truthy(&preset[key]) {
            found[key] = preset[key].clone();
        }
    }
    found
}

/// The built-in presets: `{host, org, presets, error}`. No file: none and no error.
pub fn built_in(file: &Path) -> Value {
    let empty = json!({"host": null, "org": null, "presets": [], "error": null});
    let name = file
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let raw: Value = match fs::read_to_string(file) {
        Ok(body) => match serde_json::from_str(&body) {
            Ok(raw) => raw,
            Err(why) => {
                return json!({"host": null, "org": null, "presets": [], "error": format!("{name}: not readable ({why})")})
            }
        },
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return empty,
        Err(why) => {
            return json!({"host": null, "org": null, "presets": [], "error": format!("{name}: not readable ({why})")})
        }
    };
    let wrong = problems(&raw, false);
    if !wrong.is_empty() {
        return json!({"host": null, "org": null, "presets": [], "error": format!("{name}: {}", wrong.iter().take(3).cloned().collect::<Vec<_>>().join("; "))});
    }
    let presets: Vec<Value> = raw["presets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| kept(p, &raw["host"]))
        .collect();
    json!({"host": raw["host"], "org": raw["org"].as_str().unwrap_or(""), "presets": presets, "error": null})
}

/// Your presets file: `{presets, hidden, error, detail}`.
pub fn read_local(state_dir: &StateDir) -> Value {
    let empty = json!({"presets": [], "hidden": [], "error": null});
    let file = state_dir.join(LOCAL);
    let raw: Value = match fs::read_to_string(&file) {
        Ok(body) => match serde_json::from_str(&body) {
            Ok(raw) => raw,
            Err(why) => {
                return json!({"presets": [], "hidden": [], "error": format!("{LOCAL}: not readable ({why})"), "detail": why.to_string()})
            }
        },
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return empty,
        Err(why) => {
            return json!({"presets": [], "hidden": [], "error": format!("{LOCAL}: not readable ({why})"), "detail": why.to_string()})
        }
    };
    let wrong = problems(&raw, true);
    if !wrong.is_empty() {
        return json!({"presets": [], "hidden": [], "error": format!("{LOCAL}: {}", wrong.iter().take(3).cloned().collect::<Vec<_>>().join("; ")), "detail": wrong.join("\n")});
    }
    let presets: Vec<Value> = raw["presets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| kept(p, &Value::Null))
        .collect();
    json!({"presets": presets, "hidden": raw["hidden"].as_array().cloned().unwrap_or_default(), "error": null})
}

pub(crate) fn lower(value: &Value) -> String {
    text(value).to_lowercase()
}

/// GET /api/presets, and what each change answers with: yours first, then the built-in ones you did not hide.
pub fn answer(state_dir: &StateDir, builtin: &Path) -> Value {
    let (built, local) = (built_in(builtin), read_local(state_dir));
    let hidden: Vec<String> = local["hidden"]
        .as_array()
        .into_iter()
        .flatten()
        .map(lower)
        .collect();
    let mut presets: Vec<Value> = local["presets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let mut p = p.clone();
            p["builtIn"] = json!(false);
            p
        })
        .collect();
    let mine: Vec<String> = presets.iter().map(|p| lower(&p["title"])).collect();
    let built_list = built["presets"].as_array().cloned().unwrap_or_default();
    for preset in &built_list {
        let title = lower(&preset["title"]);
        if !hidden.contains(&title) && !mine.contains(&title) {
            let mut one = preset.clone();
            one["builtIn"] = json!(true);
            presets.push(one);
        }
    }
    let hid: Vec<Value> = built_list
        .iter()
        .filter(|p| hidden.contains(&lower(&p["title"])))
        .map(|p| p["title"].clone())
        .collect();
    json!({"host": built["host"], "org": built["org"], "presets": presets, "hidden": hid, "error": built["error"],
        "local": {"path": state_dir.join(LOCAL), "error": local["error"]}})
}
