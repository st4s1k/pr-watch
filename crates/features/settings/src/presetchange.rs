//! The changes to your presets: save, delete and restore, under one lock, each written whole at once.
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use prw_core::log::{self, Logs};
use prw_core::statedir::StateDir;
use serde_json::{json, Map, Value};

use crate::pattern;
use crate::presetcheck::{checks, text};
use crate::presets::{answer, built_in, lower, read_local, LOCAL};

const LOCAL_HELP: &str = "Your own team presets, and the built-in ones you hid: written by the dashboard (Settings, Team presets). The format of presets/default-presets.json, with each preset's host in it and the evidence optional; 'hidden' lists the titles of the built-in presets not offered here.";
/// Changes from two tabs at once are both kept.
static LOCK: Mutex<()> = Mutex::new(());

/// `change(local)` on your presets file, under its lock. What it returns is the answer; only an answer with `ok` writes
/// the file back, whole, and its `activity` goes to the settings log. A file that could not be read is kept as
/// presets.json.broken and a new one started.
fn change_local(state_dir: &StateDir, change: impl FnOnce(&mut Value) -> Value) -> Value {
    let _lock = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let found = read_local(state_dir);
    let broke = !found["error"].is_null();
    let mut mine = json!({"presets": if broke { json!([]) } else { found["presets"].clone() }, "hidden": if broke { json!([]) } else { found["hidden"].clone() }});
    let mut answer = change(&mut mine);
    if answer["ok"] != json!(true) {
        return answer;
    }
    let file = state_dir.join(LOCAL);
    if broke {
        let _ = fs::rename(&file, state_dir.join(format!("{LOCAL}.broken")));
        answer["message"] = json!(format!(
            "{}. {LOCAL} could not be read: kept as {LOCAL}.broken",
            answer["message"].as_str().unwrap_or("")
        ));
    }
    let body = serde_json::to_string_pretty(
        &json!({"_help": LOCAL_HELP, "presets": mine["presets"], "hidden": mine["hidden"]}),
    )
    .unwrap_or_default();
    let temp = state_dir.join(format!("{LOCAL}.tmp"));
    if let Err(why) = fs::create_dir_all(state_dir)
        .and_then(|()| fs::write(&temp, format!("{body}\n")))
        .and_then(|()| fs::rename(&temp, &file))
    {
        return json!({"ok": false, "message": format!("{LOCAL} is not saved: {why}")});
    }
    if let Some(line) = answer
        .as_object_mut()
        .and_then(|map| map.remove("activity"))
        .and_then(|l| l.as_str().map(String::from))
    {
        Logs::new(state_dir).line(log::SETTINGS, &line);
    }
    answer
}

fn missing(title: &str, what: &str) -> Value {
    json!({"ok": false, "message": format!("{what}: no team preset called {}", if title.is_empty() { "(none)" } else { title })})
}

fn with(state_dir: &StateDir, builtin: &Path, said: Value) -> Value {
    let mut all = answer(state_dir, builtin);
    all.as_object_mut()
        .into_iter()
        .for_each(|map| map.extend(said.as_object().cloned().unwrap_or_default()));
    all
}

/// The manager's form as a preset, tidied: text trimmed, an empty short name is the repo's own, an empty host is `host`.
fn from_form(raw: &Value, host: &str) -> Value {
    let own_host = if text(&raw["host"]).is_empty() {
        host.to_string()
    } else {
        text(&raw["host"])
    };
    let mut preset = json!({"title": text(&raw["title"]), "host": own_host, "jira_team": text(&raw["jira_team"]), "repos": []});
    for entry in raw["repos"].as_array().into_iter().flatten() {
        let (repo, own) = (text(&entry["repo"]), text(&entry["host"]));
        let mut item = json!({"repo": repo, "name": if text(&entry["name"]).is_empty() { repo.rsplit('/').next().unwrap_or("").to_string() } else { text(&entry["name"]) },
            "auto_review": entry["auto_review"] != json!(false), "evidence": text(&entry["evidence"])});
        if !own.is_empty() && own.to_lowercase() != own_host.to_lowercase() {
            item["host"] = json!(own);
        }
        if let Some(list) = preset["repos"].as_array_mut() {
            list.push(item);
        }
    }
    let ends: Vec<String> = ["from", "to"]
        .iter()
        .map(|end| text(&raw["hours"][end]))
        .collect();
    if ends.iter().any(|end| !end.is_empty()) {
        let shown = |end: &String| pattern::hhmm(end).unwrap_or_else(|| end.clone());
        preset["hours"] = json!({"from": shown(&ends[0]), "to": shown(&ends[1])});
    }
    let every = text(&raw["check_interval"]);
    if !every.is_empty() {
        preset["check_interval"] = every
            .parse::<i64>()
            .map_or_else(|_| json!(every), |n| json!(n));
    }
    for key in ["groups", "rules"] {
        if crate::defaults::truthy(&raw[key]) {
            preset[key] = raw[key].clone();
        }
    }
    preset
}

/// POST /api/presets/save {"title": the preset of yours it replaces ("" for a new one), "base": that preset as the page
/// loaded it, "preset": the manager's form}.
pub fn save(state_dir: &StateDir, builtin: &Path, github_host: &str, request: &Value) -> Value {
    let preset = from_form(&request["preset"], github_host);
    let (was, base) = (
        text(&request["title"]),
        request["base"].as_object().map(|map| {
            Value::Object(
                map.iter()
                    .filter(|(key, _)| *key != "builtIn")
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            )
        }),
    );
    let mut errors = Map::new();
    for (field, said) in checks(&preset, true) {
        errors.entry(field).or_insert(json!(said));
    }
    let built: Vec<String> = built_in(builtin)["presets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| lower(&p["title"]))
        .collect();
    let said = change_local(state_dir, |local| {
        let titles: Vec<String> = local["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| lower(&p["title"]))
            .collect();
        let at = titles.iter().position(|title| *title == was.to_lowercase());
        if !was.is_empty() && at.is_none() {
            let mut gone = missing(&was, "Preset not saved");
            gone["conflict"] = json!("gone");
            return gone;
        }
        if let (Some(at), Some(base)) = (at.filter(|_| !was.is_empty()), &base) {
            if local["presets"][at] != *base {
                return json!({"ok": false, "conflict": "changed", "message": format!("{was} changed in another tab since you opened it")});
            }
        }
        let title = lower(&preset["title"]);
        if built.contains(&title) && title != was.to_lowercase() {
            errors
                .entry("title")
                .or_insert(json!("a built-in preset has this title"));
        } else if title != was.to_lowercase() && titles.contains(&title) {
            errors
                .entry("title")
                .or_insert(json!("another preset of yours has this title"));
        }
        if !errors.is_empty() {
            return json!({"ok": false, "errors": errors, "message": "Some fields need a fix."});
        }
        match at.filter(|_| !was.is_empty()) {
            Some(at) => local["presets"][at] = preset.clone(),
            None => local["presets"]
                .as_array_mut()
                .into_iter()
                .for_each(|list| list.push(preset.clone())),
        }
        json!({"ok": true, "errors": {}, "message": format!("Saved {}", text(&preset["title"])), "activity": format!("team preset saved: {}", text(&preset["title"]))})
    });
    with(state_dir, builtin, said)
}

/// POST /api/presets/delete {"title"}: a preset of yours is deleted; a built-in one is only hidden here.
pub fn delete(state_dir: &StateDir, builtin: &Path, request: &Value) -> Value {
    let title = text(&request["title"]);
    let built: Vec<String> = built_in(builtin)["presets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| text(&p["title"]))
        .collect();
    let said = change_local(state_dir, |local| {
        let at = local["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .position(|p| lower(&p["title"]) == title.to_lowercase());
        if let Some(at) = at {
            let gone = local["presets"]
                .as_array_mut()
                .map(|list| list.remove(at))
                .unwrap_or_default();
            return json!({"ok": true, "message": format!("Deleted {}", text(&gone["title"])), "activity": format!("team preset deleted: {}", text(&gone["title"]))});
        }
        let Some(name) = built
            .iter()
            .find(|found| found.to_lowercase() == title.to_lowercase())
        else {
            return missing(&title, "Preset not deleted");
        };
        let mut said =
            json!({"ok": true, "message": format!("Hid {name}: Restore built-ins brings it back")});
        if !local["hidden"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|h| lower(h) == name.to_lowercase())
        {
            local["hidden"]
                .as_array_mut()
                .into_iter()
                .for_each(|list| list.push(json!(name)));
            said["activity"] = json!(format!("team preset hidden: {name}"));
        }
        said
    });
    with(state_dir, builtin, said)
}

/// POST /api/presets/restore: the built-in presets you hid are offered again.
pub fn restore(state_dir: &StateDir, builtin: &Path) -> Value {
    let built: Vec<String> = built_in(builtin)["presets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| text(&p["title"]))
        .collect();
    let said = change_local(state_dir, |local| {
        let hidden: Vec<String> = local["hidden"]
            .as_array()
            .into_iter()
            .flatten()
            .map(lower)
            .collect();
        let back: Vec<&String> = built
            .iter()
            .filter(|title| hidden.contains(&title.to_lowercase()))
            .collect();
        local["hidden"] = json!([]);
        if back.is_empty() {
            return json!({"ok": true, "message": "No built-in preset was hidden"});
        }
        let names = back
            .iter()
            .map(|b| b.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        json!({"ok": true, "message": format!("Back: {names}"), "activity": format!("team presets shown again: {names}")})
    });
    with(state_dir, builtin, said)
}
