//! Save itself: config.json written whole at once, the old one kept as config.json.bak, and what changed in the
//! settings log (the Activity panel's "config changed" lines).
use std::fs;
use std::path::Path;

use prw_core::{log, paths};
use serde_json::{json, Value};

use crate::defaults::expanded;
use crate::file::{moved, read_raw};

/// One change: the key, its old value and its new one (null, null for a repo that comes or goes).
pub type Change = (String, Value, Value);

/// Write `clean` as config.json (`backup`: the version that reads goes to config.json.bak first, one that does not to
/// config.json.broken), then one line of what changed, with `by`.
pub fn save(state_dir: &Path, clean: &Value, backup: bool, by: &str) -> Result<(), String> {
    let file = paths::config(state_dir);
    let old = read_raw(state_dir);
    if backup && file.exists() {
        let target = if old.is_ok() { "bak" } else { "broken" };
        let temp = file.with_extension("json.bak.tmp");
        fs::copy(&file, &temp)
            .and_then(|_| fs::rename(&temp, file.with_extension(format!("json.{target}"))))
            .map_err(|why| format!("the backup is not kept: {why}"))?;
    }
    let mut written = clean.clone();
    if let Some(map) = written.as_object_mut() {
        map.remove("state_dir");
    }
    let text = serde_json::to_string_pretty(&written).map_err(|why| why.to_string())?;
    let temp = file.with_extension("json.tmp");
    fs::create_dir_all(state_dir)
        .and_then(|()| fs::write(&temp, format!("{text}\n")))
        .and_then(|()| fs::rename(&temp, &file))
        .map_err(|why| format!("{} is not saved: {why}", file.display()))?;
    if let Ok(Some(old)) = old {
        let said = changes(&old, clean)
            .iter()
            .map(|(key, old, new)| text_of(key, old, new))
            .collect::<Vec<_>>()
            .join(", ");
        if !said.is_empty() {
            let said = if said.chars().count() <= 900 {
                said
            } else {
                format!("{}…", said.chars().take(899).collect::<String>())
            };
            log::line_in(
                state_dir,
                log::SETTINGS,
                &format!("config changed: {said} ({by})"),
            );
        }
    }
    Ok(())
}

fn text_of(key: &str, old: &Value, new: &Value) -> String {
    if key.ends_with(" added") || key.ends_with(" removed") {
        return key.into();
    }
    let shown = |value: &Value| {
        let text = match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        if text.chars().count() <= 40 {
            text
        } else {
            format!("{}…", text.chars().take(39).collect::<String>())
        }
    };
    format!("{key}: {} → {}", shown(old), shown(new))
}

/// The keys a save changes, compared as the features read them (a default written out is no change; a repo by its own
/// keys): `check_interval`, `repos.web added`.
pub fn changes(old: &Value, new: &Value) -> Vec<Change> {
    let (before, after) = (expanded(&moved(old)), expanded(&moved(new)));
    let mut found = Vec::new();
    walk(&before, &after, "", &mut found);
    let by_repo = |config: &Value| -> Vec<(String, Value)> {
        config["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|repo| Some((repo["repo"].as_str()?.to_string(), repo.clone())))
            .collect()
    };
    let (olds, news) = (by_repo(old), by_repo(new));
    let name = |repo: &Value| {
        repo["name"].as_str().map(String::from).unwrap_or_else(|| {
            repo["repo"]
                .as_str()
                .unwrap_or("")
                .rsplit('/')
                .next()
                .unwrap_or("")
                .to_string()
        })
    };
    let mut all: Vec<&String> = olds.iter().chain(&news).map(|(full, _)| full).collect();
    all.sort_by_key(|full| {
        name(
            &news
                .iter()
                .chain(&olds)
                .find(|(f, _)| f == *full)
                .map(|(_, r)| r.clone())
                .unwrap_or_default(),
        )
    });
    all.dedup();
    for full in all {
        let (one, two) = (
            olds.iter().find(|(f, _)| f == full),
            news.iter().find(|(f, _)| f == full),
        );
        match (one, two) {
            (Some((_, one)), Some((_, two))) => {
                let mut keys: Vec<&String> = one
                    .as_object()
                    .into_iter()
                    .chain(two.as_object())
                    .flat_map(|m| m.keys())
                    .collect();
                keys.sort();
                keys.dedup();
                for key in keys
                    .into_iter()
                    .filter(|key| one[key.as_str()] != two[key.as_str()])
                {
                    found.push((
                        format!("repos.{}.{key}", name(two)),
                        one[key.as_str()].clone(),
                        two[key.as_str()].clone(),
                    ));
                }
            }
            (Some((_, one)), None) => found.push((
                format!("repos.{} removed", name(one)),
                Value::Null,
                Value::Null,
            )),
            (None, Some((_, two))) => found.push((
                format!("repos.{} added", name(two)),
                Value::Null,
                Value::Null,
            )),
            (None, None) => {}
        }
    }
    found
}

fn walk(one: &Value, two: &Value, path: &str, found: &mut Vec<Change>) {
    let mut keys: Vec<&String> = one
        .as_object()
        .into_iter()
        .chain(two.as_object())
        .flat_map(|m| m.keys())
        .collect();
    keys.sort();
    keys.dedup();
    for key in keys {
        if key == "repos" && path.is_empty() {
            continue;
        }
        let (a, b) = (&one[key.as_str()], &two[key.as_str()]);
        if a.is_object() && b.is_object() {
            walk(a, b, &format!("{path}{key}."), found);
        } else if a != b {
            found.push((format!("{path}{key}"), a.clone(), b.clone()));
        }
    }
}

/// Change rows for the page: `{"key", "now", "back"}`.
pub fn rows(changes: Vec<Change>) -> Vec<Value> {
    changes
        .into_iter()
        .map(|(key, now, back)| json!({"key": key, "now": now, "back": back}))
        .collect()
}
