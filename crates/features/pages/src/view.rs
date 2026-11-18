//! One Settings section as the template draws it: its settings shown first and under Advanced, each part with its
//! value, choices and error, what Search keeps, and whether anything was changed since the last save.
use prw_settings::apply::READ_STARTS_WITH;
use serde_json::{json, Map, Value};

use crate::claudedefault::Claude;
use crate::custom::CustomIntervals;
use crate::docspage::DocsPage;
use crate::interval::Interval;
use crate::repos;
use crate::rules;
use crate::rulesview;
use crate::sections;
use crate::table::{self, Kind, Lines, Part, Setting};
use crate::themes::Themes;
use crate::values::{canon, groups_of, shown, Doc};

pub struct Ask<'a> {
    pub doc: &'a Doc,
    pub defaults: &'a Value,
    pub connected: bool,
    pub find: &'a str,
    /// The texts a form sent: they stay in the fields, so a refused save keeps what was typed.
    pub sent: &'a [(String, String)],
    pub errors: &'a Map<String, Value>,
    /// What GitHub was asked and did not answer: a repo's row says its own (`repos.<n>`) in grey.
    pub notes: &'a Map<String, Value>,
    /// config.json as the form would make it (the saved one with the sent texts put in): the groups the rules read.
    pub edited: &'a Value,
    /// What the tools list: `{presets: [...], mine: {...}}`.
    pub tools: &'a Value,
    /// Claude Code's own model and effort: what the Default choices of a model row say.
    pub claude: &'a Claude,
    /// The custom intervals saved before: each interval list offers them next to its presets.
    pub custom: &'a CustomIntervals,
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

/// The settings that share one grid: PR Watch's share of the plan, and where it stops.
const GRID: [&str; 2] = ["PR Watch may use", "Stop PR Watch when I'm at"];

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

/// What the form sent for `key`, else what is saved, as the page's text: a gate's or a row's other part's value.
fn current(ask: &Ask, key: &str) -> String {
    let part = table::SETTINGS
        .iter()
        .flat_map(|s| s.parts)
        .find(|p| p.key == key);
    let Some(part) = part else {
        return String::new();
    };
    let typed = ask.sent.iter().rev().find(|(name, _)| name == key);
    typed.map_or_else(
        || shown(ask.doc, ask.defaults, part),
        |(_, text)| canon(part, text),
    )
}

/// The choices of a Model or Effort cell: Default says what Claude Code runs (`claudedefault.rs`); the effort's follows
/// the row's model.
/// The grey example of a field whose default is empty: a made-up one, so an empty field never reads as a divider.
fn example(key: &str) -> &'static str {
    match key {
        "jira_site" => "https://your-company.atlassian.net",
        "jira_team" => "Platform",
        "auto_review.max_lines" | "auto_review.max_per_day" => "no limit",
        "tickets.testing_statuses" => "Verify, UAT",
        "update_branch" => "main",
        _ => "",
    }
}

fn named(ask: &Ask, key: &str) -> Option<Vec<(String, String)>> {
    let rest = key.strip_prefix("auto_review.models.")?;
    let (kind, field) = rest.rsplit_once('.')?;
    match field {
        "model" => Some(ask.claude.models()),
        "effort" => Some(
            ask.claude
                .efforts(&current(ask, &format!("auto_review.models.{kind}.model"))),
        ),
        _ => None,
    }
}

/// The template kind of a part and its choices (a Pick's, a Status's).
fn kind_and_choices(ask: &Ask, part: &Part, value: &str) -> (&'static str, Vec<Value>) {
    match part.kind {
        Kind::Switch => ("switch", vec![]),
        Kind::Text => ("text", vec![]),
        Kind::Number => ("number", vec![]),
        Kind::Time(_) => ("time", vec![]),
        Kind::Clock => ("clock", vec![]),
        Kind::Look if part.key == "ui.theme" => ("theme", vec![]),
        Kind::Look => ("motion", vec![]),
        Kind::Lines(_) => ("lines", vec![]),
        Kind::Repos => ("repos", vec![]),
        Kind::Action(_) => ("action", vec![]),
        Kind::Rules => ("rules", vec![]),
        Kind::Tool(_) => ("tool", vec![]),
        Kind::Status(none) => {
            let mut all = if none.is_empty() {
                vec![]
            } else {
                vec![json!({"v": "—", "l": none, "on": value == "—"})]
            };
            if value != "—" {
                all.push(json!({"v": value, "l": value, "on": true}));
            }
            ("pick", all)
        }
        Kind::Pick(listed) => {
            let listed: Vec<(String, String)> = named(ask, part.key).unwrap_or_else(|| {
                listed
                    .iter()
                    .map(|(v, l)| (v.to_string(), l.to_string()))
                    .collect()
            });
            let mut all: Vec<Value> = listed
                .iter()
                .map(|(v, l)| json!({"v": v, "l": l, "on": *v == value}))
                .collect();
            if !value.is_empty() && !listed.iter().any(|(v, _)| *v == value) {
                all.push(json!({"v": value, "l": value, "on": true}));
            }
            ("pick", all)
        }
    }
}

/// The grey hint of an empty field: its default, else a made-up example.
fn placeholder_of(ask: &Ask, part: &Part) -> String {
    let default = part.key.split('.').fold(ask.defaults, |at, name| &at[name]);
    let placeholder = match default {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    };
    if placeholder.is_empty() {
        example(part.key).to_string()
    } else {
        placeholder
    }
}

/// The gate of a part and, for the usage read, the limit its first tick picks.
fn add_gate(ask: &Ask, part: &Part, shown_part: &mut Value) {
    if !part.gate.is_empty() {
        shown_part["gate"] = json!(part.gate);
        shown_part["off"] = json!(current(ask, part.gate) != "1");
    }
    if part.gate == "usage.read" && ask.find.trim().is_empty() {
        // the limit a first tick of the read picks: the list fills itself with it, so it shows what Save writes. Not
        // under a search, which may draw only some of the lists: a fill of some would make Save skip the others
        let limit = part.key.rsplit('.').next();
        if let Some((_, start)) = READ_STARTS_WITH.iter().find(|(key, _)| Some(*key) == limit) {
            shown_part["start"] = json!(start.to_string());
        }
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
    let (kind, choices) = kind_and_choices(ask, part, &value);
    let lines = value.lines().count();
    let placeholder = placeholder_of(ask, part);
    let on = value == "1";
    let mut shown_part = json!({
        "label": part.label, "key": part.key, "fid": part.key.replace('.', "_"), "kind": kind, "url": if let Kind::Action(url) = part.kind { url } else { "" },
        "value": value, "on": on, "choices": choices, "unit": part.label.starts_with('('), "gate": "", "off": false, "start": "", "statuses": "", "follows": "", "error": match part.kind {
            Kind::Rules => "",
            // a tool says its own, but for the four Claude Code switches: a press that failed says why under the switch
            Kind::Tool(tool) if template(tool) != "extra" => "",
            Kind::Repos => ask.errors.get(part.key).and_then(Value::as_str).unwrap_or(""),
            _ => error_of(ask.errors, part.key).unwrap_or(""),
        },
        "placeholder": if matches!(part.kind, Kind::Text | Kind::Number | Kind::Clock) { placeholder } else { String::new() },
        "rows": if matches!(part.kind, Kind::Lines(Lines::Plain | Lines::Groups)) { (lines + 2).clamp(3, 12) } else { 1 },
        // a look nothing is kept for: the page follows macOS until a pick
        "unset": matches!(part.kind, Kind::Look) && ask.doc.get(part.key).is_null(),
    });
    if let Kind::Time(of) = part.kind {
        shown_part["time"] = Interval::view(of, &value, ask.custom.of(of));
    }
    if part.key == "ui.theme" {
        shown_part["theme"] = Themes::view(&value);
    }
    if matches!(part.kind, Kind::Lines(Lines::Groups)) {
        let each: Vec<Value> = groups_of(&value)
            .into_iter()
            .map(|(name, logins)| json!({"name": name, "logins": logins}))
            .collect();
        shown_part["groups"] = json!(each);
    }
    if let Kind::Status(none) = part.kind {
        shown_part["statuses"] = json!(none);
    }
    if part.key.starts_with("auto_review.models.") && part.key.ends_with(".effort") {
        shown_part["follows"] = json!(ask.claude.follows().to_string());
    }
    add_gate(ask, part, &mut shown_part);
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
/// `repos.<n>`), its grey note (a read GitHub did not answer), its details open when that error is about one of them,
/// and the host a blank one has.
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
            let details = ["short name", "host", "local folder", "auto-rebase check"]
                .iter()
                .any(|word| error.starts_with(word));
            let note = ask
                .notes
                .get(&format!("repos.{n}"))
                .and_then(Value::as_str)
                .unwrap_or("");
            json!({"n": n, "repo": row.repo, "on": row.review, "name": row.short(), "host": row.host,
                "folder": row.folder, "rebase_check": row.rebase_check, "error": error, "note": note,
                "open": details})
        })
        .collect();
    let failed = rows.iter().any(|row| row["error"] != json!(""));
    // Automatic review off for all: each repo's Auto review switch says so, and does nothing
    let review_off = current(ask, "auto_review.on") != "1";
    json!({"rows": rows, "host": host, "failed": failed, "review_off": review_off})
}

fn item(
    ask: &Ask,
    setting: &Setting,
    head: &str,
    seen: Option<&rulesview::View>,
    docs: Option<&DocsPage>,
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
            "line": false, "grid": false, "id": table::slug(setting.name), "name": setting.name, "help": setting.help, "more": docs.map_or_else(String::new, |docs| docs.rest(setting.name)), "head": head,
            "models": parts.len() == 2 && parts[0].0["label"] == json!("Model") && parts[1].0["label"] == json!("Effort"),
            "wide": setting.parts.iter().any(|p| matches!(p.kind, Kind::Rules | Kind::Repos | Kind::Lines(Lines::Groups) | Kind::Tool("presets" | "effective" | "instructions" | "permission_rules" | "usage_numbers" | "statuses"))),
            "bare": setting.parts.iter().any(|p| matches!(p.kind, Kind::Tool("usage_numbers"))),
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
    let docs = sections::find(section).map(|found| &found.docs);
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
        let (mut view, edited, failed) = item(ask, setting, head, seen.as_ref(), docs);
        changed += usize::from(edited);
        let models = view["models"] == json!(true);
        view["first_model"] = json!(models && !models_before[at]);
        models_before[at] = models;
        forced_open |= setting.advanced && failed;
        let list = if setting.advanced {
            &mut advanced
        } else {
            &mut first
        };
        if GRID.contains(&setting.name) {
            // the limits are one grid (heads over two columns, a row each), as the old page drew them
            let rows = list.last_mut().filter(|last| last["grid"] == json!(true));
            if let Some(grid) = rows {
                if let Some(rows) = grid["rows"].as_array_mut() {
                    rows.push(view);
                }
                continue;
            }
            view = json!({"line": false, "grid": true, "id": view["id"], "name": view["name"], "head": view["head"],
                "first_model": false, "failed": view["failed"], "rows": [view]});
        }
        list.push(view);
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
        .map(|(name, text)| line(name, text, ask.edited))
        .collect()
}

/// One problem as the page says it: what the key names (`table::named`), then the words; the key `_` names nothing.
pub(crate) fn line(key: &str, text: &Value, raw: &Value) -> String {
    let text = text.as_str().unwrap_or("");
    if key == "_" {
        text.to_string()
    } else {
        format!("{}: {text}", table::named(key, raw))
    }
}
