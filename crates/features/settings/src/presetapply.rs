//! A team preset merged into a config, and what that changes: the preview the page shows before it saves the merged
//! config its normal way. Nothing is written here.
use prw_core::statedir::StateDir;
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::file::{hours_of, hours_on, read_raw};
use crate::presetcheck::text;
use crate::{pattern, presets};

fn window_text(hours: &Value) -> String {
    if hours["on"] == json!(false) {
        "off (always)".into()
    } else if hours["from"] == hours["to"] {
        "all day".into()
    } else {
        format!("{}–{}", text(&hours["from"]), text(&hours["to"]))
    }
}

fn interval_text(seconds: &Value) -> String {
    match seconds.as_i64() {
        Some(0) => "manual".into(),
        Some(n) if n % 3600 == 0 => format!("{} h", n / 3600),
        Some(n) if n % 60 == 0 => format!("{} min", n / 60),
        Some(n) => format!("{n} s"),
        None => seconds.to_string(),
    }
}

fn level_name(level: &str) -> &'static str {
    match level {
        "full" => "Full review",
        "comments" => "Comments only",
        "ask" => "Only when you ask",
        _ => "Not reviewed",
    }
}

/// What a rule sets, for the preview: "Full review, manual approve".
fn rule_text(rule: &Value) -> String {
    let mut parts: Vec<String> = rule["review_level"]
        .as_str()
        .filter(|l| ["full", "comments", "ask", "none"].contains(l))
        .map(|l| vec![level_name(l).to_string()])
        .unwrap_or_default();
    for (key, on, off) in [
        ("auto_approve", "approve when clear", "manual approve"),
        (
            "suggest_conflicts",
            "suggest conflict fixes",
            "no conflict fixes",
        ),
        (
            "investigate_checks",
            "look into failing checks",
            "no check investigation",
        ),
    ] {
        if let Some(value) = rule[key].as_bool() {
            parts.push((if value { on } else { off }).into());
        }
    }
    if parts.is_empty() {
        "nothing".into()
    } else {
        parts.join(", ")
    }
}

fn short_name(entry: &Value) -> String {
    let name = text(&entry["name"]);
    if name.is_empty() {
        text(&entry["repo"])
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_string()
    } else {
        name
    }
}

/// A config with a team preset merged in, and what that changes. Its repos are added, or take the preset's switches
/// where they are watched already; a repo the preset does not list stays and is only named. Returns (merged, changes).
pub fn apply(config: &Value, preset: &Value) -> (Value, Value) {
    let mut merged = config.clone();
    if !merged.is_object() {
        merged = json!({});
    }
    let mut repos: Vec<Value> = merged["repos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e.is_object())
        .cloned()
        .collect();
    let mut host = Some(text(&merged["github_host"]))
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "github.com".into());
    let mut settings: Vec<Value> = Vec::new();
    let preset_host = text(&preset["host"]);
    if repos.is_empty() && host.to_lowercase() != preset_host.to_lowercase() {
        settings.push(json!({"what": "GitHub host", "from": host, "to": preset_host}));
        merged["github_host"] = json!(preset_host);
        host = preset_host.clone();
    }
    let place = |entry: &Value, host: &str| {
        (
            Some(text(&entry["host"]))
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| host.to_string())
                .to_lowercase(),
            text(&entry["repo"]).to_lowercase(),
        )
    };
    let mut taken: Vec<String> = repos.iter().map(short_name).collect();
    let (mut listed, mut added, mut changed, mut same) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::<String>::new());
    for item in preset["repos"].as_array().into_iter().flatten() {
        let home = Some(text(&item["host"]))
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| preset_host.clone());
        let key = (home.to_lowercase(), text(&item["repo"]).to_lowercase());
        listed.push(key.clone());
        let at = repos.iter().position(|entry| place(entry, &host) == key);
        let Some(at) = at else {
            let (base, mut name, mut count) = (text(&item["name"]), text(&item["name"]), 2);
            while taken.contains(&name) {
                name = format!("{base}-{count}");
                count += 1;
            }
            taken.push(name.clone());
            let mut entry = json!({"repo": item["repo"], "name": name});
            if item["auto_review"] != json!(true) {
                entry["auto_review"] = json!(false);
            }
            if home.to_lowercase() != host.to_lowercase() {
                entry["host"] = json!(home);
            }
            let mut shown = item.clone();
            shown["name"] = json!(name);
            shown["host"] = entry["host"].clone();
            added.push(shown);
            repos.push(entry);
            continue;
        };
        let entry = &mut repos[at];
        let wants = item["auto_review"] == json!(true);
        if (entry["auto_review"] != json!(false)) != wants {
            let what = format!(
                "automatic review {}",
                if wants { "off → on" } else { "on → off" }
            );
            if wants {
                entry.as_object_mut().map(|map| map.remove("auto_review"));
            } else {
                entry["auto_review"] = json!(false);
            }
            changed.push(json!({"repo": item["repo"], "name": short_name(entry), "what": [what], "evidence": item["evidence"]}));
        } else {
            same.push(short_name(entry));
        }
    }
    let kept: Vec<String> = repos
        .iter()
        .filter(|entry| !listed.contains(&place(entry, &host)))
        .map(short_name)
        .collect();
    merged["repos"] = json!(repos);
    if let Some(hours) = preset["hours"].as_object().filter(|h| !h.is_empty()) {
        let saved = hours_of(&merged);
        let end = |key: &str, default: &str| {
            saved[key]
                .as_str()
                .and_then(pattern::hhmm)
                .unwrap_or_else(|| default.into())
        };
        let before = json!({"on": hours_on(&merged), "from": end("from", "08:00"), "to": end("to", "19:00")});
        let end = |key: &str| {
            hours
                .get(key)
                .and_then(Value::as_str)
                .and_then(pattern::hhmm)
                .unwrap_or_default()
        };
        let after = json!({"on": true, "from": end("from"), "to": end("to")});
        if before != after {
            settings.push(json!({"what": "Working hours", "from": window_text(&before), "to": window_text(&after)}));
            merged["working_hours"] = after;
            if let Some(review) = merged["auto_review"].as_object_mut() {
                review.remove("hours");
            }
        }
    }
    if let Some(every) = preset["check_interval"].as_i64() {
        let before = merged["check_interval"].clone();
        let before = if crate::defaults::empty(&before) {
            json!(60)
        } else {
            before
        };
        if before != json!(every) {
            settings.push(json!({"what": "Check PRs every", "from": interval_text(&before), "to": interval_text(&json!(every))}));
            merged["check_interval"] = json!(every);
        }
    }
    if let Some(team) = preset["jira_team"].as_str().filter(|t| !t.is_empty()) {
        if text(&merged["jira_team"]).is_empty() {
            settings.push(json!({"what": "Jira team", "from": "none", "to": team}));
            merged["jira_team"] = json!(team);
        }
    }
    settings.extend(rules(&mut merged, preset));
    (
        merged,
        json!({"added": added, "changed": changed, "same": same, "kept": kept, "settings": settings}),
    )
}

/// A preset's groups and rules into `merged`, adding only.
fn rules(merged: &mut Value, preset: &Value) -> Vec<Value> {
    let mut said = Vec::new();
    let mut groups: Map<String, Value> = merged["groups"].as_object().cloned().unwrap_or_default();
    for (name, logins) in preset["groups"].as_object().into_iter().flatten() {
        let have: Vec<String> = groups
            .get(name)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|l| l.as_str().map(String::from))
            .collect();
        let new: Vec<String> = logins
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|l| l.as_str().map(String::from))
            .filter(|l| !have.iter().any(|k| k.to_lowercase() == l.to_lowercase()))
            .collect();
        if !new.is_empty() {
            let all: Vec<String> = have.iter().chain(&new).cloned().collect();
            said.push(json!({"what": format!("Group {name}"), "from": if have.is_empty() { "none".into() } else { have.join(", ") }, "to": all.join(", ")}));
            groups.insert(name.clone(), json!(all));
        }
    }
    let mut list: Vec<Value> = merged["rules"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r.is_object())
        .cloned()
        .collect();
    let mark =
        |rule: &Value| ["repo", "author", "group"].map(|key| text(&rule[key]).to_lowercase());
    for item in preset["rules"].as_array().into_iter().flatten() {
        let place = [
            text(&item["repo"])
                .rsplit('/')
                .next()
                .unwrap_or("")
                .to_string(),
            Some(text(&item["group"]))
                .filter(|g| !g.is_empty())
                .unwrap_or_else(|| text(&item["author"])),
        ];
        let place = place
            .iter()
            .filter(|p| !p.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" · ");
        match list.iter_mut().find(|rule| mark(rule) == mark(item)) {
            None => {
                list.push(item.clone());
                said.push(
                    json!({"what": format!("Rule {place}"), "from": "none", "to": rule_text(item)}),
                );
            }
            Some(found) => {
                let keys = [
                    "review_level",
                    "auto_approve",
                    "suggest_conflicts",
                    "investigate_checks",
                ];
                if keys
                    .iter()
                    .any(|key| item.get(*key).is_some() && found[*key] != item[*key])
                {
                    let before = rule_text(found);
                    for key in keys.iter().filter(|key| item.get(**key).is_some()) {
                        found[*key] = item[*key].clone();
                    }
                    said.push(json!({"what": format!("Rule {place}"), "from": before, "to": rule_text(found)}));
                }
            }
        }
    }
    for (key, value) in [
        ("groups", Value::Object(groups.clone())),
        ("rules", json!(list.clone())),
    ] {
        let empty = value.as_object().is_some_and(Map::is_empty)
            || value.as_array().is_some_and(Vec::is_empty);
        match (empty, merged.as_object_mut()) {
            (true, Some(map)) => map.remove(key),
            (false, Some(map)) => map.insert(key.into(), value),
            (_, None) => None,
        };
    }
    said
}

/// POST /api/presets/preview {"title", "config"}: that preset merged into the page's config, with the changes.
pub fn preview(state_dir: &StateDir, builtin: &Path, request: &Value) -> Value {
    let title = text(&request["title"]);
    let found = presets::answer(state_dir, builtin);
    let preset = found["presets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| text(&p["title"]).to_lowercase() == title.to_lowercase());
    let Some(preset) = preset else {
        let message = found["error"].as_str().map_or_else(
            || {
                format!(
                    "no team preset called {}",
                    if title.is_empty() { "(none)" } else { &title }
                )
            },
            String::from,
        );
        return json!({"ok": false, "message": message});
    };
    let config = if request["config"].is_object() {
        request["config"].clone()
    } else {
        read_raw(state_dir)
            .ok()
            .flatten()
            .unwrap_or_else(|| json!({}))
    };
    let (merged, changes) = apply(&config, preset);
    json!({"ok": true, "title": preset["title"], "config": merged, "changes": changes})
}
