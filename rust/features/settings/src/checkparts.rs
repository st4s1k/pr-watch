//! The parts of Save's check that have a shape of their own: Automatic review's settings, the working hours, each
//! feature's block and the repo rows.
use serde_json::{json, Map, Value};

use crate::check::Form;
use crate::defaults::{self, given, truthy};
use crate::fields::field;
use crate::file::{expand, hours_of, hours_on};
use crate::{pattern, rows};

/// Automatic review's settings as Save keeps them.
pub(crate) fn review(form: &mut Form) -> Value {
    let own = if form.raw["auto_review"].is_object() {
        form.raw["auto_review"].clone()
    } else {
        json!({})
    };
    let defaults = defaults::auto_review();
    let mut found = Map::new();
    for key in ["on", "background"] {
        found.insert(key.into(), json!(truthy(&given(key, &own, &defaults))));
    }
    for key in [
        "session_minutes",
        "stay_open_minutes",
        "quiet_minutes",
        "max_wait",
    ] {
        found.insert(
            key.into(),
            form.number(&format!("auto_review.{key}"), &own, &defaults),
        );
    }
    let at_once = if own["at_once"].is_object() {
        own["at_once"].clone()
    } else {
        json!({})
    };
    let queues: Map<String, Value> = ["prs", "mine"]
        .iter()
        .map(|queue| {
            (
                queue.to_string(),
                form.number(
                    &format!("auto_review.at_once.{queue}"),
                    &at_once,
                    &defaults["at_once"],
                ),
            )
        })
        .collect();
    found.insert("at_once".into(), Value::Object(queues));
    found.insert(
        "mine".into(),
        json!({"on": own["mine"]["on"].as_bool().unwrap_or(true)}),
    );
    for key in ["models", "model", "effort"] {
        if !defaults::empty(&own[key]) {
            found.insert(key.into(), own[key].clone());
        }
    }
    let busy = given("when_busy", &own, &defaults)
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();
    form.check("auto_review.when_busy", &json!(busy));
    found.insert("when_busy".into(), json!(busy));
    for key in ["max_lines", "max_per_day"] {
        let value = form.number(&format!("auto_review.{key}"), &own, &defaults);
        found.insert(
            key.into(),
            if value == json!(0) {
                Value::Null
            } else {
                value
            },
        );
    }
    Value::Object(found)
}

pub(crate) fn hours(form: &mut Form, top: &Value) {
    let saved = hours_of(&form.raw);
    let mut working = Map::new();
    working.insert("on".into(), json!(hours_on(&form.raw)));
    for end in ["from", "to"] {
        let value = given(end, &saved, &top["working_hours"]);
        let shown = value
            .as_str()
            .and_then(pattern::hhmm)
            .map_or_else(|| value.clone(), |text| json!(text));
        working.insert(end.into(), shown);
        form.check(&format!("working_hours.{end}"), &value);
    }
    form.clean
        .insert("working_hours".into(), Value::Object(working));
}

/// Each feature's block: each key given or its default; a key its block no longer names is dropped.
pub(crate) fn blocks(form: &mut Form) {
    for (name, defaults) in defaults::blocks() {
        let told = if form.raw[name].is_object() {
            form.raw[name].clone()
        } else {
            json!({})
        };
        let mut block = Map::new();
        for (key, _) in defaults.as_object().into_iter().flatten() {
            let at = format!("{name}.{key}");
            let value = if field(&at)
                .is_some_and(|rule| matches!(rule.test, crate::fields::Test::Number { .. }))
            {
                form.number(&at, &told, &defaults)
            } else {
                given(key, &told, &defaults)
            };
            block.insert(key.clone(), value);
        }
        form.clean.insert(name.into(), Value::Object(block));
    }
    let method = form.clean["auto_merge"]["method"].clone();
    form.check("auto_merge.method", &method);
}

pub(crate) fn repos(form: &mut Form, github_host: &str) -> Vec<Value> {
    let (mut found, mut names): (Vec<Value>, Vec<String>) = (Vec::new(), Vec::new());
    let me = form.clean["me"].as_str().unwrap_or("").to_string();
    let entries = form.raw["repos"].as_array().cloned().unwrap_or_default();
    for (index, entry) in entries.iter().enumerate() {
        let text = |key: &str| entry[key].as_str().unwrap_or("").trim().to_string();
        let repo = text("repo");
        let name = Some(text("name"))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| repo.rsplit('/').next().unwrap_or("").to_string());
        let host = text("host");
        let field = format!("repos.{index}");
        if let Some(problem) = rows::repo_problem(&repo, &name, &host, &names) {
            form.errors.insert(field.clone(), json!(problem));
        }
        names.push(name.clone());
        let mut cleaned = Map::new();
        cleaned.insert("repo".into(), json!(repo));
        cleaned.insert("name".into(), json!(name));
        if entry["auto_review"] == json!(false) {
            cleaned.insert("auto_review".into(), json!(false));
        }
        if let Some(level) = entry["review_level"]
            .as_str()
            .filter(|l| rows::LEVEL_NAMES.contains(l))
        {
            cleaned.insert("review_level".into(), json!(level));
        }
        for key in rows::RULE_SWITCHES {
            if let Some(on) = entry[key].as_bool() {
                cleaned.insert(key.into(), json!(on));
            }
        }
        let check = entry["auto_rebase"]["check"]
            .as_str()
            .map(str::trim)
            .unwrap_or("");
        if !check.is_empty() {
            cleaned.insert("auto_rebase".into(), json!({"check": check}));
        }
        let folder = text("folder");
        if !folder.is_empty() {
            cleaned.insert("folder".into(), json!(folder));
            if !expand(&folder).join(".git").exists() && !form.errors.contains_key(&field) {
                form.errors.insert(
                    field.clone(),
                    json!(format!("local folder: {folder} is not a git folder")),
                );
            }
        }
        if !host.is_empty() && host != github_host {
            cleaned.insert("host".into(), json!(host));
        }
        let own = text("me");
        if !own.is_empty() && own != me {
            cleaned.insert("me".into(), json!(own));
        }
        found.push(Value::Object(cleaned));
    }
    found
}
