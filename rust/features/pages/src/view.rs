//! One Settings section as the template draws it: its settings shown first and under Advanced, each part with its
//! value, choices and error, what Search keeps, and whether anything was changed since the last save.
use prw_settings::defaults::empty;
use serde_json::{json, Map, Value};

use crate::repos;
use crate::rules;
use crate::rulesview;
use crate::table::{self, Kind, Lines, Part, Setting};
use crate::values::{canon, shown, Doc};

pub struct Ask<'a> {
    pub doc: &'a Doc,
    pub defaults: &'a Value,
    pub connected: bool,
    pub find: &'a str,
    /// The texts a form sent: they stay in the fields, so a refused save keeps what was typed.
    pub sent: &'a [(String, String)],
    pub errors: &'a Map<String, Value>,
    /// config.json as the form would make it (the saved one with the sent texts put in): the groups the rules read.
    pub edited: &'a Value,
    /// What the tools list: `{presets: [...], mine: {...}}`.
    pub tools: &'a Value,
}

pub struct View {
    pub first: Vec<Value>,
    pub advanced: Vec<Value>,
    /// Search found something under Advanced, or a field there failed its check.
    pub forced_open: bool,
    /// How many settings of the section differ from what is saved.
    pub changed: usize,
    /// What the checks found that no field of this section shows.
    pub strays: Vec<String>,
    /// Each Rules row's `{n, found, error}`, and the Effective settings grid: what the check as you type swaps in.
    pub rule_rows: Vec<Value>,
    pub grid: Value,
}

fn matches(setting: &Setting, find: &str) -> bool {
    let hay = format!(
        "{} {} {}",
        setting.name,
        setting.help,
        setting
            .parts
            .iter()
            .map(|p| p.label)
            .collect::<Vec<_>>()
            .join(" ")
    )
    .to_lowercase();
    find.to_lowercase()
        .split_whitespace()
        .all(|word| hay.contains(word))
}

/// The settings of a section that show: those Search keeps, and not those that wait for Jira.
fn shown_settings<'a>(
    section: &'a str,
    find: &'a str,
    connected: bool,
) -> impl Iterator<Item = &'static Setting> + 'a {
    let all = find.trim().is_empty();
    table::of_section(section).filter(move |s| all || (matches(s, find) && (connected || !s.jira)))
}

/// How many settings of a section Search keeps (all of them with no search).
pub fn hits(section: &str, find: &str, connected: bool) -> usize {
    shown_settings(section, find, connected).count()
}

fn error_of<'a>(errors: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    errors
        .get(key)
        .or_else(|| {
            let under = format!("{key}.");
            errors
                .iter()
                .find(|(name, _)| name.starts_with(&under))
                .map(|(_, text)| text)
        })
        .and_then(Value::as_str)
}

/// The template of a tool (`tool_<template>.html`): the four Claude Code switches share one.
fn template(tool: &str) -> &str {
    match tool {
        "review_skills" | "waiting_prs" | "ticket_workflow" | "ticket_board" => "extra",
        other => other,
    }
}

fn part_view(ask: &Ask, part: &Part, seen: Option<&rulesview::View>) -> (Value, bool) {
    let saved = shown(ask.doc, ask.defaults, part);
    let typed = ask
        .sent
        .iter()
        .rev()
        .find(|(key, _)| key == part.key)
        .map(|(_, text)| text.as_str());
    let changed = typed.is_some_and(|text| canon(part, text) != saved);
    let value = typed.map_or(saved, |text| match part.kind {
        Kind::Switch => canon(part, text),
        _ => text.to_string(),
    });
    let (kind, choices) = match part.kind {
        Kind::Switch => ("switch", vec![]),
        Kind::Text => ("text", vec![]),
        Kind::Number => ("number", vec![]),
        Kind::Lines(_) => ("lines", vec![]),
        Kind::Repos => ("repos", vec![]),
        Kind::Action(_) => ("action", vec![]),
        Kind::Rules => ("rules", vec![]),
        Kind::Tool(_) => ("tool", vec![]),
        Kind::Pick(listed) => {
            let mut all: Vec<Value> = listed
                .iter()
                .map(|(v, l)| json!({"v": v, "l": l, "on": *v == value}))
                .collect();
            if !value.is_empty() && !listed.iter().any(|(v, _)| *v == value) {
                all.push(json!({"v": value, "l": value, "on": true}));
            }
            ("pick", all)
        }
    };
    let lines = value.lines().count();
    let default = part.key.split('.').fold(ask.defaults, |at, name| &at[name]);
    let placeholder = match default {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    };
    let on = value == "1";
    let mut shown_part = json!({
        "label": part.label, "key": part.key, "fid": part.key.replace('.', "_"), "kind": kind, "url": if let Kind::Action(url) = part.kind { url } else { "" },
        "value": value, "on": on, "choices": choices, "error": match part.kind {
            Kind::Rules | Kind::Tool(_) => "",
            Kind::Repos => ask.errors.get(part.key).and_then(Value::as_str).unwrap_or(""),
            _ => error_of(ask.errors, part.key).unwrap_or(""),
        },
        "placeholder": if matches!(part.kind, Kind::Text | Kind::Number) && !empty(default) { placeholder } else { String::new() },
        "rows": if matches!(part.kind, Kind::Lines(Lines::Plain | Lines::Groups)) { (lines + 2).clamp(3, 12) } else { 1 },
    });
    match (part.kind, seen) {
        (Kind::Rules, Some(seen)) => shown_part["rules"] = seen.rules.clone(),
        (Kind::Repos, _) => shown_part["repos"] = repo_rows(ask, &value),
        (Kind::Tool(tool), seen) => {
            shown_part["tool"] = json!(tool);
            shown_part["template"] = json!(template(tool));
            shown_part["data"] = match (tool, seen) {
                ("effective", Some(seen)) => seen.grid.clone(),
                _ => ask.tools[tool].clone(),
            };
        }
        _ => {}
    }
    (shown_part, changed)
}

/// The Repos rows as the template draws them: each with its error (what a refused save or the check said of it, under
/// `repos.<n>`), its details open when that error is about one of them, and the host a blank one has.
fn repo_rows(ask: &Ask, value: &str) -> Value {
    let host = Some(ask.doc.get("github_host"))
        .and_then(Value::as_str)
        .filter(|host| !host.is_empty())
        .unwrap_or("github.com")
        .to_string();
    let rows: Vec<Value> = repos::from_text(value)
        .iter()
        .enumerate()
        .map(|(n, row)| {
            let error = ask
                .errors
                .get(&format!("repos.{n}"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let details = ["short name", "host", "local folder"]
                .iter()
                .any(|word| error.starts_with(word));
            json!({"n": n, "repo": row.repo, "on": row.review, "name": row.short(), "host": row.host,
                "folder": row.folder, "rebase_check": row.rebase_check, "error": error, "open": details})
        })
        .collect();
    let failed = rows.iter().any(|row| row["error"] != json!(""));
    json!({"rows": rows, "host": host, "failed": failed})
}

fn item(
    ask: &Ask,
    setting: &Setting,
    head: &str,
    seen: Option<&rulesview::View>,
) -> (Value, bool, bool) {
    let parts: Vec<(Value, bool)> = setting
        .parts
        .iter()
        .map(|part| part_view(ask, part, seen))
        .collect();
    let changed = parts.iter().any(|(_, changed)| *changed);
    let failed = parts
        .iter()
        .any(|(view, _)| view["error"] != json!("") || view["repos"]["failed"] == json!(true));
    (
        json!({
            "line": false, "id": table::slug(setting.name), "name": setting.name, "help": setting.help, "head": head,
            "models": parts.len() == 2 && parts[0].0["label"] == json!("Model") && parts[1].0["label"] == json!("Effort"),
            "wide": setting.parts.iter().any(|p| matches!(p.kind, Kind::Rules | Kind::Repos | Kind::Tool("presets" | "effective" | "instructions" | "permission_rules" | "usage_numbers" | "statuses"))),
            "parts": parts.into_iter().map(|(view, _)| view).collect::<Vec<_>>(), "failed": failed,
        }),
        changed,
        failed,
    )
}

pub fn build(section: &str, ask: &Ask) -> View {
    let (mut first, mut advanced) = (vec![], vec![]);
    let (mut changed, mut forced_open, mut line_done) = (0, false, false);
    let mut models_before = [false; 2];
    let mut heads = [String::new(), String::new()];
    let seen = (section == "repos").then(|| {
        let typed = ask.sent.iter().rev().find(|(key, _)| key == "rules");
        let rows = typed.map_or_else(
            || rules::listed(&ask.doc.raw),
            |(_, text)| rules::from_text(text),
        );
        rulesview::build(ask.edited, &rows, ask.errors)
    });
    for setting in shown_settings(section, ask.find, ask.connected) {
        let at = usize::from(setting.advanced);
        if setting.jira && !ask.connected {
            if !line_done && !setting.advanced {
                let name = if setting.group.is_empty() {
                    setting.name
                } else {
                    setting.group
                };
                first.push(json!({"line": true, "id": table::slug(name), "name": name}));
                line_done = true;
            }
            continue;
        }
        let head = if !setting.group.is_empty() && heads[at] != setting.group {
            heads[at] = setting.group.to_string();
            setting.group
        } else {
            ""
        };
        let (mut view, edited, failed) = item(ask, setting, head, seen.as_ref());
        changed += usize::from(edited);
        let models = view["models"] == json!(true);
        view["first_model"] = json!(models && !models_before[at]);
        models_before[at] = models;
        forced_open |= setting.advanced && failed;
        if setting.advanced {
            &mut advanced
        } else {
            &mut first
        }
        .push(view);
    }
    forced_open |= !ask.find.trim().is_empty() && !advanced.is_empty();
    View {
        first,
        advanced,
        forced_open,
        changed,
        strays: strays(section, ask),
        rule_rows: seen.as_ref().map_or_else(Vec::new, rulesview::rows),
        grid: seen.map_or(Value::Null, |seen| seen.grid),
    }
}

fn strays(section: &str, ask: &Ask) -> Vec<String> {
    let keys: Vec<&str> = table::of_section(section)
        .flat_map(|s| s.parts.iter().map(|p| p.key))
        .collect();
    ask.errors
        .iter()
        .filter(|(name, _)| {
            !keys
                .iter()
                .any(|key| *name == key || name.starts_with(&format!("{key}.")))
        })
        .map(|(name, text)| {
            let text = text.as_str().unwrap_or("");
            if name == "_" {
                text.to_string()
            } else {
                format!("{name}: {text}")
            }
        })
        .collect()
}
