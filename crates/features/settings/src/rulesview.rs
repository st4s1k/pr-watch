//! The Rules rows and the Effective settings grid as the templates draw them: each row in the group of its kind with
//! what the check found on it, and the grid of what every repo and author gets.
use crate::defaults::Defaults;
use crate::effective;
use serde_json::{json, Map, Value};

use crate::rules::{self, Row, GROUPS};

/// What the Rules part and the grid show: the rows by group, the new ones after, and the grid.
pub struct View {
    pub rules: Value,
    pub grid: Value,
}

const LEVELS: [(&str, &str); 4] = [
    ("full", "Full review"),
    ("comments", "Comments only"),
    ("ask", "Only when you ask"),
    ("none", "Not reviewed"),
];
const WORDS: [(&str, &str, &str, &str); 3] = [
    ("auto_approve", "approval", "auto", "manual"),
    ("suggest_conflicts", "conflicts", "on", "off"),
    ("investigate_checks", "checks", "on", "off"),
];

fn choice(value: &str, label: &str, chosen: &str) -> Value {
    json!({"v": value, "l": label, "on": value == chosen})
}

/// The choices of a rule that is not kept yet: its levels and switches, each on "default".
pub fn blank() -> Value {
    let mut levels = vec![choice("", "default", "")];
    levels.extend(LEVELS.iter().map(|(v, l)| choice(v, l, "")));
    let switches: Vec<Value> = WORDS
        .iter()
        .map(|(key, word, yes, no)| {
            json!({"key": key, "name": format!("rules.{key}"), "label": word, "choices": [
                choice("", "default", ""), choice("on", yes, ""), choice("off", no, "")]})
        })
        .collect();
    json!({"levels": levels, "switches": switches})
}

/// The label of "default" for a setting a row leaves to the rules below: the value they give, else just "default".
fn default_label(given: &Value, key: &str) -> String {
    match &given[key]["value"] {
        Value::Null => "default".into(),
        Value::String(level) => format!(
            "default ({})",
            LEVELS
                .iter()
                .find(|(v, _)| v == level)
                .map_or(level.as_str(), |(_, l)| l)
        ),
        on => {
            let word = WORDS
                .iter()
                .find(|w| w.0 == key)
                .expect("a switch of a rule");
            format!(
                "default ({})",
                if on == &json!(true) { word.2 } else { word.3 }
            )
        }
    }
}

/// The posted position of the row each rule of `config_rules` came from, by the rule's place in config.json.
fn rule_rows(rows: &[Row], groups: &Value) -> Vec<usize> {
    rules::config_rules(rows, groups)
        .into_iter()
        .map(|(_, at)| at)
        .collect()
}

fn error_of(errors: &Map<String, Value>, index: usize) -> String {
    errors
        .get(&format!("rules.{index}"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// `raw`: config.json as it would be with the rows in it; `errors`: what the checks said of it.
pub fn build(raw: &Value, rows: &[Row], errors: &Map<String, Value>) -> View {
    let groups = &raw["groups"];
    let listed = rules::config_rules(rows, groups);
    let mut edited = raw.clone();
    edited["rules"] = json!(listed
        .iter()
        .map(|(rule, _)| rule.clone())
        .collect::<Vec<_>>());
    let table = effective::table(&Defaults::expanded(&edited));
    let by_config = rule_rows(rows, groups);

    // where each posted row is drawn: its group, in the order they come
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by_key(|at| rules::zone(&rows[*at], groups));
    let place = |posted: usize| order.iter().position(|at| *at == posted).unwrap_or(posted);

    let empty = json!({});
    let mut cards: Vec<Value> = rows
        .iter()
        .enumerate()
        .map(|(posted, row)| {
            // a blank row has nothing to check and nothing to default to
            let at = by_config.iter().position(|p| *p == posted);
            let (found, given) = at.map_or((&empty, &empty), |at| {
                (
                    &table["rules"][at]["findings"],
                    &table["rules"][at]["defaults"],
                )
            });
            let error = at.map_or(String::new(), |at| error_of(errors, at));
            let switches: Vec<Value> = WORDS
                .iter()
                .enumerate()
                .map(|(i, (key, word, yes, no))| {
                    json!({"key": key, "name": format!("rules.{key}"), "label": word, "choices": [
                        choice("", &default_label(given, key), &row.switches[i]),
                        choice("on", yes, &row.switches[i]), choice("off", no, &row.switches[i])]})
                })
                .collect();
            let mut levels = vec![choice(
                "",
                &default_label(given, "review_level"),
                &row.level,
            )];
            levels.extend(LEVELS.iter().map(|(v, l)| choice(v, l, &row.level)));
            card(
                row,
                groups,
                Place {
                    n: place(posted),
                    zone: rules::zone(row, groups),
                },
                levels,
                switches,
                found,
                &error,
            )
        })
        .collect();
    cards.sort_by_key(|card| card["n"].as_u64());

    let zones: Vec<Value> = GROUPS
        .iter()
        .enumerate()
        .map(|(at, (key, title, line, ranks))| {
            let mine: Vec<Value> = cards
                .iter()
                .filter(|c| c["zone"] == json!(at))
                .cloned()
                .collect();
            let mut kinds = ranks.to_vec();
            kinds.dedup();
            json!({"key": key, "title": title, "line": line, "ranks": kinds, "rows": mine})
        })
        .collect();
    let fresh: Vec<Value> = cards
        .iter()
        .filter(|c| c["zone"] == json!(GROUPS.len()))
        .cloned()
        .collect();
    View {
        rules: json!({"groups": zones, "fresh": fresh, "next": rows.len(), "fixed": fixed(&Defaults::expanded(&edited)),
            "repos": table["grid"]["repos"], "authors": authors(raw), "logins": logins(raw), "group_names": groups_json(raw),
            "refused": rules::refusals().to_string()}),
        grid: table["grid"].clone(),
    }
}

/// The names of the groups, as JSON for the page's script (it tells a group from a login).
fn groups_json(raw: &Value) -> String {
    json!(raw["groups"]
        .as_object()
        .map_or(vec![], |g| g.keys().cloned().collect::<Vec<_>>()))
    .to_string()
}

/// The logins the page knows: the members of the groups, then those a rule names.
fn logins(raw: &Value) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    let named = raw["groups"]
        .as_object()
        .into_iter()
        .flatten()
        .flat_map(|(_, members)| members.as_array().cloned().unwrap_or_default());
    let by_rule = raw["rules"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|rule| rule["author"].as_str().map(|a| json!(a)));
    for login in named
        .chain(by_rule)
        .filter_map(|v| v.as_str().map(String::from))
    {
        if !all.contains(&login) {
            all.push(login);
        }
    }
    all
}

/// What the author's list offers: the groups first, then the logins.
fn authors(raw: &Value) -> Vec<String> {
    let mut all: Vec<String> = raw["groups"]
        .as_object()
        .map_or(vec![], |g| g.keys().cloned().collect());
    all.extend(logins(raw));
    all
}

/// The built-in rules as read-only lines: how each repo's PRs are reviewed by its Auto review switch, and Everyone's by
/// Automatic review, Reviews and Automation.
fn fixed(config: &Value) -> Value {
    let given = effective::built_in(config);
    let level = |value: &Value| value.as_str().unwrap_or("ask").to_string();
    let words = |level: &str| match level {
        "none" => "are",
        "ask" => "are reviewed",
        _ => "get",
    };
    let named = |level: &str| {
        LEVELS
            .iter()
            .find(|(v, _)| *v == level)
            .map_or(level, |(_, label)| *label)
            .to_string()
    };
    let repos: Vec<Value> = given["repos"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|repo| {
            let level = level(&repo["level"]);
            json!({"name": repo["name"], "verb": words(&level), "level": named(&level),
                "source": format!("Auto review switch {} · Repos, above", if repo["on"] == json!(true) { "on" } else { "off" })})
        })
        .collect();
    let all = &given["everyone"];
    let level = level(&all["review_level"]);
    let switches: Vec<Value> = WORDS
        .iter()
        .map(|(key, word, yes, no)| json!({"word": word, "value": if all[key] == json!(true) { yes } else { no }}))
        .collect();
    json!({"repos": repos, "everyone": {"verb": words(&level), "level": named(&level), "switches": switches,
        "source": "Automatic review switch · Settings › Automation"}})
}

/// Where a row stands: its place in the list and the group of its kind.
struct Place {
    n: usize,
    zone: usize,
}

fn card(
    row: &Row,
    groups: &Value,
    place: Place,
    levels: Vec<Value>,
    switches: Vec<Value>,
    found: &Value,
    error: &str,
) -> Value {
    let Place { n, zone } = place;
    json!({"n": n, "repo": row.repo, "who": row.who, "level": row.level, "new": row.new,
        "levels": levels, "switches": switches, "found": found, "error": error,
        "hidden": row.level == "none", "zone": zone, "rank": row.rank(groups)})
}

/// What the check as you type swaps in for each row: `{n, found, error}`.
pub fn rows(view: &View) -> Vec<Value> {
    let mut all: Vec<Value> = view.rules["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|group| group["rows"].as_array().cloned().unwrap_or_default())
        .chain(view.rules["fresh"].as_array().cloned().unwrap_or_default())
        .map(|row| json!({"n": row["n"], "found": row["found"], "error": row["error"]}))
        .collect();
    all.sort_by_key(|row| row["n"].as_u64());
    all
}
