//! What is wrong with a team preset, and with a presets file: the rules the manager and the files are held to.
use serde_json::{json, Value};

use crate::fields::{broken, field};
use crate::{pattern, rows};

/// A value as trimmed text: null is "".
pub fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.trim().to_string(),
        other => other.to_string(),
    }
}

const REPO_KEYS: [&str; 4] = ["repo", "name", "auto_review", "evidence"];

/// What is wrong with one preset, as (field, text) pairs. A preset of yours (`local`) needs no evidence.
pub fn checks(preset: &Value, local: bool) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut add = |field: &str, said: &str| found.push((field.to_string(), said.to_string()));
    if text(&preset["title"]).is_empty() {
        add("title", "no title");
    }
    if preset.get("host").is_some() && !(pattern::HOST.1)(preset["host"].as_str().unwrap_or("")) {
        add("host", "a host name, e.g. github.com");
    }
    if !preset["jira_team"].is_null() && !preset["jira_team"].is_string() {
        add("jira_team", "jira_team is not text");
    }
    let repos = preset["repos"].as_array().filter(|repos| !repos.is_empty());
    if repos.is_none() {
        add("repos", "no repos");
    }
    let needed: &[&str] = if local { &REPO_KEYS[..3] } else { &REPO_KEYS };
    let (mut seen, mut names): (Vec<(String, String)>, Vec<String>) = (Vec::new(), Vec::new());
    for (index, entry) in repos.into_iter().flatten().enumerate() {
        let field = format!("repos.{index}");
        if !entry.is_object() || needed.iter().any(|key| entry.get(*key).is_none()) {
            add("repos", &format!("each repo needs {}", needed.join(", ")));
            continue;
        }
        let (repo, name, host) = (
            text(&entry["repo"]),
            text(&entry["name"]),
            text(&entry["host"]),
        );
        let place = (
            if host.is_empty() {
                text(&preset["host"])
            } else {
                host.clone()
            }
            .to_lowercase(),
            repo.to_lowercase(),
        );
        if !(pattern::REPO.1)(&repo) {
            add(&field, "not owner/name");
        } else if seen.contains(&place) {
            add(&field, "listed twice");
        }
        if !(pattern::NAME.1)(&name) || names.contains(&name) {
            add(&field, "short name must be unique, letters/digits/dashes");
        }
        if !host.is_empty() && !(pattern::HOST.1)(&host) {
            add(&field, "host must be a host name");
        }
        if !entry["auto_review"].is_boolean() {
            add(&field, "auto_review is true or false");
        }
        if !local && text(&entry["evidence"]).is_empty() {
            add(&field, "no evidence");
        }
        seen.push(place);
        names.push(name);
    }
    if let Some(hours) = preset.get("hours").filter(|h| !h.is_null()) {
        let fits = ["from", "to"]
            .iter()
            .all(|end| hours[end].as_str().and_then(pattern::hhmm).is_some());
        if !fits {
            add(
                "hours",
                "from and to, a time of day, 24 h (HH:MM, e.g. 08:00)",
            );
        }
    }
    if let (Some(every), Some(rule)) = (
        preset.get("check_interval").filter(|e| !e.is_null()),
        field("check_interval"),
    ) {
        if !every.is_i64() || broken(rule, every).is_some() {
            add("check_interval", rule.rule);
        }
    }
    if !preset["groups"].is_null() || !preset["rules"].is_null() {
        let groups = if preset["groups"].is_null() {
            json!({})
        } else {
            preset["groups"].clone()
        };
        let rules = if preset["rules"].is_null() {
            json!([])
        } else {
            preset["rules"].clone()
        };
        let (_, _, problem) = rows::review_rules(&json!({"groups": groups, "rules": rules}));
        if problem.is_some() || !rules.is_array() {
            add(
                "rules",
                &problem.map_or_else(|| "rules: a list".into(), |(_, said)| said),
            );
        }
    }
    found
}

/// What is wrong with a presets file, one plain sentence each; none: it can be used.
pub fn problems(raw: &Value, local: bool) -> Vec<String> {
    if !raw.is_object() {
        return vec!["not a JSON object".into()];
    }
    let mut found = Vec::new();
    if !local && !(pattern::HOST.1)(raw["host"].as_str().unwrap_or("")) {
        found.push("host: a host name, e.g. github.com".to_string());
    }
    if local
        && !raw
            .get("hidden")
            .is_none_or(|h| h.as_array().is_some_and(|l| l.iter().all(Value::is_string)))
    {
        found.push("hidden: a list of titles".into());
    }
    let Some(presets) = raw["presets"].as_array() else {
        found.push("presets: a list".into());
        return found;
    };
    let mut titles: Vec<String> = Vec::new();
    for (index, preset) in presets.iter().enumerate() {
        if !preset.is_object() {
            found.push(format!("preset {}: not an object", index + 1));
            continue;
        }
        let title = text(&preset["title"]);
        let place = if title.is_empty() {
            format!("preset {}", index + 1)
        } else {
            title.clone()
        };
        if !title.is_empty() && titles.contains(&title.to_lowercase()) {
            found.push(format!("{place}: listed twice"));
        }
        titles.push(title.to_lowercase());
        let mut one = preset.clone();
        if local && one["host"].is_null() {
            one["host"] = json!("");
        }
        for (field, said) in checks(&one, local) {
            match field
                .strip_prefix("repos.")
                .and_then(|at| at.parse::<usize>().ok())
            {
                Some(at) => found.push(format!(
                    "{place}: {}: {said}",
                    text(&preset["repos"][at]["repo"])
                )),
                None if ["host", "hours", "check_interval", "rules"].contains(&field.as_str()) => {
                    found.push(format!("{place}: {field}: {said}"))
                }
                None => found.push(format!("{place}: {said}")),
            }
        }
    }
    found
}
