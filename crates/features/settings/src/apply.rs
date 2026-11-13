//! POST /api/config: a form checked and saved. `check` stops after the checks; a save from the phone may not change what
//! points at other places (`RISKY`); the old file is kept as config.json.bak.
use prw_core::statedir::StateDir;

use serde_json::{json, Map, Value};

use crate::check::{asked, validate};
use crate::file::{broken, read_raw};
use crate::keep;
use crate::save::save;

/// A Settings save from the phone may not change these.
pub const RISKY: [&str; 9] = [
    "github_host",
    "me",
    "label",
    "tickets_dir",
    "reference_repos",
    "jira_site",
    "update_branch",
    "auto_update",
    "session_list",
];
/// Who an Undo's save is, in the settings log.
pub const UNDO_BY: &str = "dashboard: Undo last save";

fn checks(config: &Value) -> Vec<(String, String)> {
    config["repos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|repo| {
            Some((
                repo["name"].as_str()?.to_string(),
                repo["auto_rebase"]["check"].as_str()?.to_string(),
            ))
        })
        .collect()
}

/// What the phone's save changes that it may not, as `{field: text}`.
fn phone_errors(state_dir: &StateDir, clean: &Value) -> Map<String, Value> {
    let Ok(Some(saved)) = read_raw(state_dir) else {
        return Map::new();
    };
    let (_, now) = validate(&saved, false);
    let mut errors: Map<String, Value> = RISKY
        .iter()
        .filter(|key| clean[**key] != now[**key])
        .map(|key| ((*key).to_string(), json!("change this on the Mac itself")))
        .collect();
    let before = checks(&now);
    if checks(clean).iter().any(|(name, command)| {
        before
            .iter()
            .find(|(n, _)| n == name)
            .is_none_or(|(_, c)| c != command)
    }) {
        errors.insert(
            "repos".into(),
            json!("an Auto-rebase check runs on the Mac: change it on the Mac itself"),
        );
    }
    errors
}

/// The limits the first read starts with: week 20 %, no 5 h cap, both stops 90 %. The page fills its lists with them at
/// the tick (`prw-pages`), so it shows what this save writes.
pub const READ_STARTS_WITH: [(&str, i64); 3] =
    [("week", 20), ("stop_week", 90), ("stop_window", 90)];

/// Turning the read on with no limit set picks the limits it starts with (a save that sets one keeps its own).
fn read_turned_on(saved: Option<&Value>, clean: &mut Value) {
    let was_on = saved.is_some_and(|saved| saved["usage"]["read"] == json!(true));
    let none_set = ["week", "window", "stop_week", "stop_window"]
        .iter()
        .all(|key| {
            matches!(&clean["usage"][*key], Value::Null) || clean["usage"][*key] == json!("")
        });
    if was_on || clean["usage"]["read"] != json!(true) || !none_set {
        return;
    }
    for (key, value) in READ_STARTS_WITH {
        clean["usage"][key] = json!(value);
    }
}

/// The answer of a save: `{"ok", "errors", "notes", "config", "applied"}`. The notes are what GitHub was asked and did
/// not answer: they refuse nothing.
pub fn apply(
    state_dir: &StateDir,
    raw: &Value,
    check_only: bool,
    remote: bool,
    by: Option<&str>,
) -> Value {
    if let Some(why) = broken(state_dir).filter(|_| by != Some(UNDO_BY)) {
        return json!({"ok": false, "errors": {"_": format!("{why}: Undo last save, or fix it by hand first")}, "config": raw});
    }
    let saved = read_raw(state_dir).ok().flatten();
    // an Undo puts the old version back whole; any other save keeps what its form leaves out
    let raw = &match saved.as_ref().filter(|_| by != Some(UNDO_BY)) {
        Some(saved) => keep::omitted(saved, raw),
        None => raw.clone(),
    };
    let (found, mut clean) = asked(raw);
    let (mut errors, notes) = (found.errors, found.notes);
    if remote && errors.is_empty() {
        errors = phone_errors(state_dir, &clean);
    }
    if !errors.is_empty() || check_only {
        return json!({"ok": errors.is_empty(), "errors": errors, "notes": notes, "config": clean});
    }
    let phone_on = saved
        .as_ref()
        .is_some_and(|saved| saved["phone_access"] == json!(true));
    read_turned_on(saved.as_ref(), &mut clean);
    clean["phone_access"] = json!(phone_on);
    let existed = state_dir.config().exists();
    let who = by.unwrap_or(if remote {
        "phone: Settings"
    } else {
        "dashboard: Settings"
    });
    if let Err(why) = save(state_dir, &clean, true, who) {
        return json!({"ok": false, "errors": {"_": why.to_string()}, "config": clean});
    }
    let applied = format!(
        "config.json saved{}",
        if existed {
            " (previous version: config.json.bak)"
        } else {
            ""
        }
    );
    json!({"ok": true, "errors": {}, "notes": notes, "config": read_raw(state_dir).ok().flatten(), "applied": [applied]})
}
