//! POST /api/config: a form checked and saved. `check` stops after the checks; a save from the phone may not change what
//! points at other places (`RISKY`); the old file is kept as config.json.bak. What a form leaves out stays: a key the
//! saved config has and the form does not name at all (not even empty) is taken from the saved config, at the top
//! (`groups`, `rules`, `reference_repos`) and in each repo the form names (its switches, `auto_rebase`, `folder`,
//! `host`, `reviewer_group`, `me` and its short name). A key named empty is cleared.
use prw_core::statedir::StateDir;

use serde_json::{json, Map, Value};
use std::borrow::Cow;

use crate::check::{asked, validate};
use crate::file::ConfigFile;
use crate::table::{Kind, Part};
use crate::usagekeys::UsageKey;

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
/// The top-level keys only a form that names them changes.
const TOP: [&str; 3] = ["groups", "rules", "reference_repos"];

/// The keys of one repo's entry the form may leave out.
const REPO: [&str; 10] = [
    "name",
    "auto_review",
    "review_level",
    "auto_approve",
    "suggest_conflicts",
    "investigate_checks",
    "auto_rebase",
    "folder",
    "host",
    "reviewer_group",
];

/// Who an Undo's save is, in the settings log.
pub const UNDO_BY: &str = "dashboard: Undo last save";

/// The limits the first read starts with: week 20 %, no 5 h cap, both stops 90 %. The page fills its lists with them at
/// the tick (`prw-pages`), so it shows what this save writes.
pub const READ_STARTS_WITH: [(&str, i64); 3] =
    [("week", 20), ("stop_week", 90), ("stop_window", 90)];

/// One save: the state folder it reads and writes.
pub struct Apply<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Apply<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    fn file(&self) -> ConfigFile<'a> {
        ConfigFile::of(self.state_dir)
    }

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
    fn phone_errors(&self, clean: &Value) -> Map<String, Value> {
        let Ok(Some(saved)) = self.file().read_raw() else {
            return Map::new();
        };
        let (_, now) = validate(&saved, false);
        let mut errors: Map<String, Value> = RISKY
            .iter()
            .filter(|key| clean[**key] != now[**key])
            .map(|key| ((*key).to_string(), json!("change this on the Mac itself")))
            .collect();
        let before = Self::checks(&now);
        if Self::checks(clean).iter().any(|(name, command)| {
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
    pub fn apply(&self, raw: &Value, check_only: bool, remote: bool, by: Option<&str>) -> Value {
        self.run(raw, check_only, remote, by, true)
    }

    /// A save that checks the shape of the form and asks GitHub nothing, for a change that names no repo or login GitHub
    /// could refuse (a rule, a group, the reference repos, a repo's switch).
    pub fn keep(&self, raw: &Value, by: &str) -> Value {
        self.run(raw, false, false, Some(by), false)
    }

    fn run(
        &self,
        raw: &Value,
        check_only: bool,
        remote: bool,
        by: Option<&str>,
        github: bool,
    ) -> Value {
        if let Some(why) = self.file().broken().filter(|_| by != Some(UNDO_BY)) {
            return json!({"ok": false, "errors": {"_": format!("{why}: Undo last save, or fix it by hand first")}, "config": raw});
        }
        let saved = self.file().read_raw().ok().flatten();
        // an Undo puts the old version back whole; any other save keeps what its form leaves out
        let raw = &match saved.as_ref().filter(|_| by != Some(UNDO_BY)) {
            Some(saved) => Self::omitted(saved, raw),
            None => raw.clone(),
        };
        let (found, mut clean) = if github {
            asked(raw)
        } else {
            let (errors, clean) = validate(raw, false);
            (
                crate::github::Asked {
                    errors,
                    notes: Map::new(),
                },
                clean,
            )
        };
        let (mut errors, notes) = (found.errors, found.notes);
        if remote && errors.is_empty() {
            errors = self.phone_errors(&clean);
        }
        if !errors.is_empty() || check_only {
            return json!({"ok": errors.is_empty(), "errors": errors, "notes": notes, "config": clean});
        }
        let phone_on = saved
            .as_ref()
            .is_some_and(|saved| saved["phone_access"] == json!(true));
        Self::read_turned_on(saved.as_ref(), &mut clean);
        clean["phone_access"] = json!(phone_on);
        let existed = self.state_dir.config().exists();
        let who = by.unwrap_or(if remote {
            "phone: Settings"
        } else {
            "dashboard: Settings"
        });
        if let Err(why) = self.file().save(&clean, true, who) {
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
        json!({"ok": true, "errors": {}, "notes": notes, "config": self.file().read_raw().ok().flatten(), "applied": [applied]})
    }

    /// Saves one setting `key` = `value` into `config.json` as it is, with its `FIELDS` check, backup and log.
    /// An empty string removes the key, so it is its default. A key of the `usage` block (`usage.week`) is checked by its own
    /// rule, and turning the read on with no limit set starts with the page's limits, as a save of the page does.
    pub fn set(&self, key: &str, value: &Value, by: &str) -> Value {
        if let Some(usage) = UsageKey::of(key) {
            return self.set_usage(key, usage, value, by);
        }
        let rule = crate::fields::field(key);
        let part = crate::table::editable(key);
        if rule.is_none() && part.is_none() && key != "jira_team" {
            return json!({"ok": false, "errors": {key: "not a setting"}});
        }
        if let Some(part) = part.filter(|_| rule.is_none()) {
            return self.set_part(key, part, value, by);
        }
        if let Some(why) = self.file().broken() {
            return json!({"ok": false, "errors": {"_": format!("{why}: Undo last save, or fix it by hand first")}});
        }
        let normalized;
        let value = if key == "jira_site" {
            if let Some(text) = value.as_str() {
                normalized = json!(text.trim().trim_end_matches('/'));
                &normalized
            } else {
                value
            }
        } else {
            value
        };
        if let Some(rule) = rule {
            if let Some(problem) = crate::fields::broken(rule, value) {
                return json!({"ok": false, "errors": {key: problem}});
            }
        } else if !value.is_string() && !value.is_null() {
            return json!({"ok": false, "errors": {key: "must be text"}});
        }
        let mut merged = self
            .file()
            .read_raw()
            .ok()
            .flatten()
            .unwrap_or_else(|| json!({}));
        let path: Vec<&str> = key.split('.').collect();
        if value.as_str().is_some_and(|text| text.trim().is_empty()) || value.is_null() {
            Self::remove(&mut merged, &path);
        } else {
            let clean = match rule.map(|r| &r.test) {
                Some(crate::fields::Test::Number { .. }) => {
                    crate::fields::whole(value).map_or_else(|| value.clone(), |n| json!(n))
                }
                _ => match value.as_str() {
                    Some(text) => json!(text.trim()),
                    None => value.clone(),
                },
            };
            ConfigFile::put(&mut merged, &path, clean);
        }
        self.written(&merged, by)
    }

    /// One key of the table with no rule of its own saved: a switch takes on or off, a pick one of its choices, a text
    /// what it is. Empty clears it to its default.
    fn set_part(&self, key: &str, part: &Part, value: &Value, by: &str) -> Value {
        if let Some(why) = self.file().broken() {
            return json!({"ok": false, "errors": {"_": format!("{why}: Undo last save, or fix it by hand first")}});
        }
        let kept = match Self::typed(part.kind, value) {
            Ok(kept) => kept,
            Err(rule) => return json!({"ok": false, "errors": {key: rule}}),
        };
        let mut merged = self
            .file()
            .read_raw()
            .ok()
            .flatten()
            .unwrap_or_else(|| json!({}));
        let path: Vec<&str> = key.split('.').collect();
        if kept.is_null() {
            Self::remove(&mut merged, &path);
        } else {
            ConfigFile::put(&mut merged, &path, kept);
        }
        self.written(&merged, by)
    }

    /// What a part of `kind` keeps for `value`: null for empty, or the rule it breaks.
    fn typed(kind: Kind, value: &Value) -> Result<Value, Cow<'static, str>> {
        let text = match value {
            Value::Null => String::new(),
            Value::String(text) => text.trim().to_string(),
            Value::Bool(on) => on.to_string(),
            other => other.to_string(),
        };
        if text.is_empty() {
            return Ok(Value::Null);
        }
        match kind {
            Kind::Switch => match text.as_str() {
                "true" | "on" => Ok(json!(true)),
                "false" | "off" => Ok(json!(false)),
                _ => Err("on or off".into()),
            },
            Kind::Pick(choices) if !choices.iter().any(|(kept, _)| *kept == text) => {
                let names: Vec<&str> = choices.iter().map(|(kept, _)| *kept).collect();
                Err(Cow::Owned(match names.split_last() {
                    Some((last, rest)) if !rest.is_empty() => {
                        format!("one of {} or {last}", rest.join(", "))
                    }
                    _ => format!("one of {}", names.join(", ")),
                }))
            }
            Kind::Text
            | Kind::Number
            | Kind::Time(_)
            | Kind::Status(_)
            | Kind::Look
            | Kind::Clock
            | Kind::Pick(_)
            | Kind::Lines(_)
            | Kind::Repos
            | Kind::Action(_)
            | Kind::Rules
            | Kind::Tool(_) => Ok(json!(text)),
        }
    }

    /// One key of the usage block saved (`UsageKey` says what it takes). Turning the read on starts with the page's limits
    /// when none is set.
    fn set_usage(&self, key: &str, usage: &UsageKey, value: &Value, by: &str) -> Value {
        if let Some(why) = self.file().broken() {
            return json!({"ok": false, "errors": {"_": format!("{why}: Undo last save, or fix it by hand first")}});
        }
        let kept = match usage.value(value) {
            Ok(kept) => kept,
            Err(rule) => return json!({"ok": false, "errors": {key: rule}}),
        };
        let saved = self.file().read_raw().ok().flatten();
        let mut merged = saved.clone().unwrap_or_else(|| json!({}));
        let path = ["usage", usage.name];
        if kept.is_null() {
            Self::remove(&mut merged, &path);
        } else {
            ConfigFile::put(&mut merged, &path, kept);
        }
        Self::read_turned_on(saved.as_ref(), &mut merged);
        self.written(&merged, by)
    }

    /// `merged` saved as config.json, the old one kept as config.json.bak: the answer of a save of one key.
    fn written(&self, merged: &Value, by: &str) -> Value {
        let existed = self.state_dir.config().exists();
        if let Err(why) = self.file().save(merged, true, by) {
            return json!({"ok": false, "errors": {"_": why.to_string()}});
        }
        let applied = format!(
            "config.json saved{}",
            if existed {
                " (previous version: config.json.bak)"
            } else {
                ""
            }
        );
        json!({"ok": true, "errors": {}, "config": self.file().read_raw().ok().flatten(), "applied": [applied]})
    }

    fn remove(raw: &mut Value, path: &[&str]) {
        let Some((last, parents)) = path.split_last() else {
            return;
        };
        let mut at = raw;
        for name in parents {
            let Some(next) = at.get_mut(*name) else {
                return;
            };
            at = next;
        }
        if let Some(map) = at.as_object_mut() {
            map.remove(*last);
        }
    }

    fn fill(form: &mut Map<String, Value>, saved: &Value, keys: &[&str]) {
        for key in keys {
            if let (false, Some(value)) = (form.contains_key(*key), saved.get(*key)) {
                form.insert((*key).to_string(), value.clone());
            }
        }
    }

    /// `form` with what `saved` has and it leaves out.
    fn omitted(saved: &Value, form: &Value) -> Value {
        let mut kept = form.clone();
        let Some(top) = kept.as_object_mut() else {
            return kept;
        };
        Self::fill(top, saved, &TOP);
        let before = saved["repos"].as_array().cloned().unwrap_or_default();
        for entry in top
            .get_mut("repos")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            let Some(own) = entry.as_object_mut() else {
                continue;
            };
            let was = before.iter().find(|one| one["repo"] == own["repo"]);
            if let Some(was) = was {
                Self::fill(own, was, &REPO);
                if !own.contains_key("me") && was.get("me").is_some() {
                    own.insert("me".into(), was["me"].clone());
                }
            }
        }
        kept
    }
}

#[cfg(test)]
#[path = "tests/apply.rs"]
mod tests;
