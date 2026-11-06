//! A team preset as the editor holds it (a few lines of text) and as `prw_settings::presets` takes it: the repos as a
//! line each (`owner/name | short name | host | off | why`), the fields as typed, and what a preset says in one line.
use serde_json::{json, Map, Value};

use crate::settings::{one, Sent};

/// The editor's fields as they are typed. `was` is the title of the preset of yours it replaces ("" for a new one),
/// `base` that preset as it was opened, and `carry` its groups and rules, which the editor keeps as they are.
#[derive(Default, Clone)]
pub(crate) struct Editing {
    pub(crate) heading: String,
    pub(crate) was: String,
    pub(crate) base: String,
    pub(crate) carry: String,
    pub(crate) title: String,
    pub(crate) host: String,
    pub(crate) jira_team: String,
    pub(crate) hours_from: String,
    pub(crate) hours_to: String,
    pub(crate) check_interval: String,
    pub(crate) repos: String,
}

pub(crate) fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}

/// A repo of a preset as one line: `owner/name | short name | host | off | why`, the empty cells at the end left out.
fn repo_line(repo: &Value) -> String {
    let off = if repo["auto_review"] == json!(false) {
        "off"
    } else {
        ""
    };
    let mut cells = vec![
        text(repo, "repo"),
        text(repo, "name"),
        text(repo, "host"),
        off,
        text(repo, "evidence"),
    ];
    while cells.len() > 1 && cells.last().is_some_and(|cell| cell.is_empty()) {
        cells.pop();
    }
    let mut line = String::new();
    for (at, cell) in cells.iter().enumerate() {
        if at > 0 {
            line.push_str(if cell.is_empty() { " |" } else { " | " });
        }
        line.push_str(cell);
    }
    line
}

fn parse_repos(lines: &str) -> Vec<Value> {
    lines
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let cells: Vec<&str> = line.splitn(5, '|').map(str::trim).collect();
            let cell = |at: usize| cells.get(at).copied().unwrap_or("");
            json!({"repo": cell(0), "name": cell(1), "host": cell(2),
                "auto_review": !cell(3).eq_ignore_ascii_case("off"), "evidence": cell(4)})
        })
        .collect()
}

/// A preset as the editor holds it. `was` is its title when it is one of yours being changed.
pub(crate) fn editing_of(preset: &Value, heading: String, was: &str) -> Editing {
    let carry: Map<String, Value> = ["groups", "rules"]
        .into_iter()
        .filter(|key| {
            !preset[*key].is_null() && preset[*key] != json!({}) && preset[*key] != json!([])
        })
        .map(|key| (key.to_string(), preset[key].clone()))
        .collect();
    let number = |value: &Value| {
        value
            .as_i64()
            .map_or_else(|| text_of(value), |n| n.to_string())
    };
    Editing {
        heading,
        was: was.to_string(),
        base: if was.is_empty() {
            String::new()
        } else {
            clean(preset).to_string()
        },
        carry: if carry.is_empty() {
            String::new()
        } else {
            Value::Object(carry).to_string()
        },
        title: text(preset, "title").to_string(),
        host: text(preset, "host").to_string(),
        jira_team: text(preset, "jira_team").to_string(),
        hours_from: text(&preset["hours"], "from").to_string(),
        hours_to: text(&preset["hours"], "to").to_string(),
        check_interval: number(&preset["check_interval"]),
        repos: preset["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .map(repo_line)
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or("").to_string()
}

/// The preset without the mark the list adds, as the file keeps it.
fn clean(preset: &Value) -> Value {
    let mut kept = preset.clone();
    if let Some(map) = kept.as_object_mut() {
        map.remove("builtIn");
    }
    kept
}

/// What a preset says in one line: its repos, hours, check interval and Jira team.
pub(crate) fn facts(preset: &Value, host: &str) -> String {
    let repos = preset["repos"].as_array().cloned().unwrap_or_default();
    let names: Vec<&str> = repos.iter().map(|repo| text(repo, "name")).collect();
    let mut parts = vec![format!(
        "{} repo{}: {}",
        repos.len(),
        if repos.len() == 1 { "" } else { "s" },
        names.join(", ")
    )];
    let own = text(preset, "host");
    if !own.is_empty() && !own.eq_ignore_ascii_case(host) {
        parts.push(format!("on {own}"));
    }
    if preset["hours"].is_object() {
        parts.push(format!(
            "automatic review {}–{}",
            text(&preset["hours"], "from"),
            text(&preset["hours"], "to")
        ));
    }
    match preset["check_interval"].as_i64() {
        Some(0) => parts.push("manual checks".into()),
        Some(n) => parts.push(format!("a check every {n} s")),
        None => {}
    }
    if !text(preset, "jira_team").is_empty() {
        parts.push(format!("Jira team {}", text(preset, "jira_team")));
    }
    parts.join(" · ")
}

pub(crate) fn typed(sent: &Sent) -> Editing {
    let heading = if one(sent, "p_was").is_empty() {
        "New preset".to_string()
    } else {
        format!("Edit {}", one(sent, "p_was"))
    };
    Editing {
        heading,
        was: one(sent, "p_was").into(),
        base: one(sent, "p_base").into(),
        carry: one(sent, "p_carry").into(),
        title: one(sent, "p_title").into(),
        host: one(sent, "p_host").into(),
        jira_team: one(sent, "p_jira_team").into(),
        hours_from: one(sent, "p_hours_from").into(),
        hours_to: one(sent, "p_hours_to").into(),
        check_interval: one(sent, "p_check_interval").into(),
        repos: one(sent, "p_repos").into(),
    }
}

/// The form as `presets::save` takes it.
pub(crate) fn request(e: &Editing) -> Value {
    let mut preset = json!({"title": e.title, "host": e.host, "jira_team": e.jira_team,
        "hours": {"from": e.hours_from, "to": e.hours_to}, "check_interval": e.check_interval, "repos": parse_repos(&e.repos)});
    if let (Some(map), Some(carry)) = (
        preset.as_object_mut(),
        serde_json::from_str::<Value>(&e.carry)
            .ok()
            .and_then(|v| v.as_object().cloned()),
    ) {
        map.extend(carry);
    }
    json!({"title": e.was, "base": serde_json::from_str::<Value>(&e.base).unwrap_or(Value::Null), "preset": preset})
}
