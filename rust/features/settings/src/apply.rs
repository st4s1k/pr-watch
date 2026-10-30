//! POST /api/config: a form checked and saved. `check` stops after the checks; a save from the phone may not change what
//! points at other places (`RISKY`); the old file is kept as config.json.bak.
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::check::validate;
use crate::file::{broken, read_raw};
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
fn phone_errors(state_dir: &Path, clean: &Value) -> Map<String, Value> {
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

/// The answer of a save: `{"ok", "errors", "config", "applied"}`.
pub fn apply(
    state_dir: &Path,
    raw: &Value,
    check_only: bool,
    remote: bool,
    by: Option<&str>,
) -> Value {
    if let Some(why) = broken(state_dir).filter(|_| by != Some(UNDO_BY)) {
        return json!({"ok": false, "errors": {"_": format!("{why}: Undo last save, or fix it by hand first")}, "config": raw});
    }
    let (mut errors, mut clean) = validate(raw, true);
    if remote && errors.is_empty() {
        errors = phone_errors(state_dir, &clean);
    }
    if !errors.is_empty() || check_only {
        return json!({"ok": errors.is_empty(), "errors": errors, "config": clean});
    }
    let phone_on = read_raw(state_dir)
        .ok()
        .flatten()
        .is_some_and(|saved| saved["phone_access"] == json!(true));
    clean["phone_access"] = json!(phone_on);
    let existed = prw_core::paths::config(state_dir).exists();
    let who = by.unwrap_or(if remote {
        "phone: Settings"
    } else {
        "dashboard: Settings"
    });
    if let Err(why) = save(state_dir, &clean, true, who) {
        return json!({"ok": false, "errors": {"_": why}, "config": clean});
    }
    let applied = format!(
        "config.json saved{}",
        if existed {
            " (previous version: config.json.bak)"
        } else {
            ""
        }
    );
    json!({"ok": true, "errors": {}, "config": read_raw(state_dir).ok().flatten(), "applied": [applied]})
}
