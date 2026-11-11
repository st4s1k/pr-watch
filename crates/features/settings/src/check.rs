//! Save's check of every field of config.json: each field by its rule (`fields`), the lists' rows by theirs (`rows`),
//! and a field left out, null or empty takes its default. A wrong value is an error; the cleaned config holds the rest.
use serde_json::{json, Map, Value};

use crate::checkparts::{blocks, hours, repos, review};
use crate::defaults::{self, given, truthy};
use crate::fields::{broken, field, whole};
use crate::file::{expand, moved};
use crate::refs::Kind;
use crate::{github, rows};

/// `{field: what it says under it}`.
pub type Errors = Map<String, Value>;

pub(crate) struct Form {
    pub raw: Value,
    pub clean: Map<String, Value>,
    pub errors: Errors,
    pub top: Value,
}

impl Form {
    pub(crate) fn check(&mut self, key: &str, value: &Value) -> bool {
        let problem = field(key).and_then(|rule| broken(rule, value));
        if let Some(text) = problem {
            self.errors.insert(key.into(), json!(text));
        }
        problem.is_none()
    }

    /// A text key, trimmed; empty is its default. Kept in the clean config.
    pub(crate) fn text(&mut self, key: &str) -> String {
        let text = self.raw[key]
            .as_str()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map_or_else(
                || self.top[key].as_str().unwrap_or("").to_string(),
                str::to_string,
            );
        self.clean.insert(key.into(), json!(text));
        text
    }

    /// A whole number checked by its rule; empty is its default. `at` is the dotted field, `source` and `defaults` the
    /// object it is in.
    pub(crate) fn number(&mut self, at: &str, source: &Value, defaults: &Value) -> Value {
        let value = given(at.rsplit('.').next().unwrap_or(at), source, defaults);
        if self.check(at, &value) {
            whole(&value).map_or(value, |n| json!(n))
        } else {
            value
        }
    }

    pub(crate) fn list(&self, key: &str) -> Vec<String> {
        match &self.raw[key] {
            Value::String(text) => text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(String::from)
                .collect(),
            Value::Array(items) => items
                .iter()
                .filter_map(|i| i.as_str().map(String::from))
                .collect(),
            _ => Vec::new(),
        }
    }
}

fn creatable(path: &str) -> bool {
    let mut at = expand(path);
    while !at.exists() {
        match at.parent() {
            Some(parent) => at = parent.to_path_buf(),
            None => return false,
        }
    }
    at.is_dir() && std::fs::metadata(&at).is_ok_and(|meta| !meta.permissions().readonly())
}

fn reference_problem(refs: &[String]) -> Option<String> {
    let unreadable: Vec<String> = refs
        .iter()
        .filter_map(|path| {
            let why = Kind::at(&expand(path).to_string_lossy()).err()?;
            Some(format!("{path}: {why}"))
        })
        .collect();
    if !unreadable.is_empty() {
        return Some(unreadable.join("; "));
    }
    let real: Vec<_> = refs
        .iter()
        .map(|path| std::fs::canonicalize(expand(path)).unwrap_or_default())
        .collect();
    let twice: Vec<&str> = refs
        .iter()
        .enumerate()
        .filter(|(i, _)| real[..*i].contains(&real[*i]))
        .map(|(_, p)| p.as_str())
        .collect();
    (!twice.is_empty()).then(|| format!("listed twice: {}", twice.join(", ")))
}

/// (errors, cleaned config) of a form as Settings sends it. `remote` false asks GitHub nothing: the shape only.
pub fn validate(raw: &Value, remote: bool) -> (Errors, Value) {
    if remote {
        let (asked, clean) = asked(raw);
        (asked.errors, clean)
    } else {
        shape(raw)
    }
}

/// (what refuses and what is only noted, cleaned config) of a form: its shape, then GitHub's word on a form with no
/// error of its own.
pub fn asked(raw: &Value) -> (github::Asked, Value) {
    let (errors, clean) = shape(raw);
    let asked = if errors.is_empty() {
        github::checks(&clean)
    } else {
        github::Asked {
            errors,
            notes: Map::new(),
        }
    };
    (asked, clean)
}

/// (errors, cleaned config) of a form by its shape alone: GitHub is asked nothing.
fn shape(raw: &Value) -> (Errors, Value) {
    let raw = moved(raw);
    let clean = raw
        .as_object()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|(key, _)| !key.starts_with('_'))
        .collect();
    let mut form = Form {
        raw,
        clean,
        errors: Map::new(),
        top: Value::Object(defaults::top()),
    };
    let top = form.top.clone();
    form.text("title");
    let github_host = form.text("github_host");
    form.check("github_host", &json!(github_host));
    let me = form.text("me");
    form.check("me", &json!(me));
    let label = form.text("label");
    form.check("label", &json!(label));
    let interval = form.number("check_interval", &form.raw.clone(), &top);
    form.clean.insert("check_interval".into(), interval);
    for key in [
        "auto_update",
        "update_beta",
        "update_show_whats_new",
        "session_list",
        "phone_access",
    ] {
        let on = truthy(&given(key, &form.raw, &top));
        form.clean.insert(key.into(), json!(on));
    }
    if !creatable(&form.text("tickets_dir")) {
        form.errors
            .insert("tickets_dir".into(), json!("cannot be created here"));
    }
    let site = form.text("jira_site").trim_end_matches('/').to_string();
    form.clean.insert("jira_site".into(), json!(site));
    form.check("jira_site", &json!(site));
    form.text("jira_team");
    let refs = form.list("reference_repos");
    if let Some(text) = reference_problem(&refs) {
        form.errors.insert("reference_repos".into(), json!(text));
    }
    form.clean.insert("reference_repos".into(), json!(refs));
    let skips = form.list("approval_skip_checks");
    let all_text = form.raw["approval_skip_checks"]
        .as_array()
        .is_none_or(|items| {
            items
                .iter()
                .all(|i| i.as_str().is_some_and(|t| !t.trim().is_empty()))
        });
    if all_text {
        form.clean.insert(
            "approval_skip_checks".into(),
            json!(skips.iter().map(|s| s.trim()).collect::<Vec<_>>()),
        );
    } else {
        form.errors.insert(
            "approval_skip_checks".into(),
            json!("check names, one per line"),
        );
    }
    let review = review(&mut form);
    form.clean.insert("auto_review".into(), review);
    let level = given("review_level", &form.raw, &top)
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();
    form.check("review_level", &json!(level));
    form.clean.insert("review_level".into(), json!(level));
    for key in defaults::SWITCH_KEYS {
        let switch = if form.raw[key].is_object() {
            form.raw[key].clone()
        } else {
            json!({})
        };
        let parts: Map<String, Value> = top[key]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(part, _)| {
                (
                    part.clone(),
                    json!(given(part, &switch, &top[key]) == json!(true)),
                )
            })
            .collect();
        form.clean.insert(key.into(), Value::Object(parts));
    }
    let (groups, rules, problem) = rows::review_rules(&form.raw);
    form.clean.insert("groups".into(), groups);
    form.clean.insert("rules".into(), rules);
    if let Some((field, text)) = problem {
        form.errors.insert(field, json!(text));
    }
    hours(&mut form, &top);
    let after = form.number("after_hours_interval", &form.raw.clone(), &top);
    form.clean.insert("after_hours_interval".into(), after);
    blocks(&mut form);
    for key in ["update_check_interval", "merged_keep", "keep_logs_days"] {
        let value = form.number(key, &form.raw.clone(), &top);
        form.clean.insert(key.into(), value);
    }
    let branch = form.text("update_branch");
    form.check("update_branch", &json!(branch));
    let repos = repos(&mut form, &github_host);
    if repos.is_empty() {
        form.errors
            .insert("repos".into(), json!("add at least one repo"));
    }
    form.clean.insert("repos".into(), json!(repos));
    (form.errors, Value::Object(form.clean))
}
