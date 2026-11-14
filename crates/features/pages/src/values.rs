//! What a Settings field holds: read from config.json (with the page's look kept apart, `ui.*`), shown as text, and put
//! back from the text a form sends. The checks are prw-settings'; this only moves a value between JSON and text.
use prw_settings::defaults::Defaults;
use prw_settings::file::ConfigFile;
use serde_json::{json, Map, Value};

use crate::repos;
use crate::rules;
use crate::table::{Kind, Lines, Part};

/// config.json as saved, and the look kept in the page's memory.
pub struct Doc {
    pub raw: Value,
    pub ui: Value,
}

fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    key.split('.').fold(value, |value, name| &value[name])
}

impl Doc {
    pub fn get(&self, key: &str) -> &Value {
        match key.strip_prefix("ui.") {
            Some(name) => &self.ui[name],
            None => at(&self.raw, key),
        }
    }
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn group_line(name: &str, logins: &Value) -> String {
    let logins: Vec<&str> = logins
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    format!("{name}: {}", logins.join(", "))
}

/// The groups a text of `name: login, login` lines gives.
pub fn groups_of(text: &str) -> Vec<(String, Vec<String>)> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (name, logins) = line.split_once(':').unwrap_or((line, ""));
            let logins = logins
                .split(|c: char| c == ',' || c.is_whitespace())
                .map(|login| login.trim().trim_start_matches('@').to_string())
                .filter(|login| !login.is_empty())
                .collect();
            (name.trim().to_string(), logins)
        })
        .collect()
}

fn lines_of(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(String::from)
        .collect()
}

/// The text a field starts with: what is saved, else (for a list of values) the key's default.
pub fn shown(doc: &Doc, defaults: &Value, part: &Part) -> String {
    let value = doc.get(part.key);
    match part.kind {
        Kind::Action(_) | Kind::Tool(_) => String::new(),
        Kind::Look if part.key == "ui.motion" => flag(value == &json!("reduce")),
        Kind::Look => text_of(value),
        Kind::Rules => rules::canon(&rules::to_text(&rules::listed(&doc.raw))),
        Kind::Switch => match (part.key, value) {
            (key, value) if Defaults::empty(value) => flag(Defaults::truthy(at(defaults, key))),
            (_, value) => flag(Defaults::truthy(value)),
        },
        Kind::Text | Kind::Number | Kind::Clock => text_of(value),
        Kind::Time(_) | Kind::Status(_) if Defaults::empty(value) => {
            Some(text_of(at(defaults, part.key)))
                .filter(|default| !default.is_empty())
                .unwrap_or_else(|| {
                    if matches!(part.kind, Kind::Status(_)) {
                        "—"
                    } else {
                        "0"
                    }
                    .into()
                })
        }
        Kind::Time(_) | Kind::Status(_) => text_of(value),
        Kind::Pick(choices) if Defaults::empty(value) => Some(text_of(at(defaults, part.key)))
            .filter(|default| !default.is_empty())
            .unwrap_or_else(|| choices.first().map_or(String::new(), |c| c.0.to_string())),
        Kind::Pick(_) => text_of(value),
        Kind::Repos => repos::canon(&repos::to_text(&repos::listed(&doc.raw))),
        Kind::Lines(Lines::Plain) => value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n"),
        Kind::Lines(Lines::Groups) => value
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, logins)| group_line(name, logins))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn flag(on: bool) -> String {
    if on { "1" } else { "0" }.into()
}

/// What a sent text is, in the form `shown` uses: two texts that mean the same compare equal.
pub fn canon(part: &Part, sent: &str) -> String {
    match part.kind {
        Kind::Action(_) | Kind::Tool(_) | Kind::Look => String::new(),
        Kind::Rules => rules::canon(sent),
        Kind::Switch => flag(sent == "1"),
        Kind::Text
        | Kind::Number
        | Kind::Pick(_)
        | Kind::Time(_)
        | Kind::Status(_)
        | Kind::Clock => sent.trim().to_string(),
        Kind::Lines(Lines::Groups) => groups_of(sent)
            .iter()
            .map(|(name, logins)| format!("{name}: {}", logins.join(", ")))
            .collect::<Vec<_>>()
            .join("\n"),
        Kind::Repos => repos::canon(sent),
        Kind::Lines(_) => lines_of(sent).join("\n"),
    }
}

/// A number or a pick as the value config.json keeps: empty is null, a whole number a number, the rest text.
fn loose(text: &str) -> Value {
    match text.trim() {
        "" => Value::Null,
        text => text
            .parse::<i64>()
            .map_or_else(|_| json!(text), |n| json!(n)),
    }
}

/// `sent` put in the document where `part` keeps it.
pub fn set(doc: &mut Doc, part: &Part, sent: &str) {
    let value = match part.kind {
        Kind::Action(_) | Kind::Tool(_) | Kind::Look => return,
        Kind::Rules => {
            let list = rules::config_rules(&rules::from_text(sent), &doc.raw["groups"]);
            json!(list.into_iter().map(|(rule, _)| rule).collect::<Vec<_>>())
        }
        Kind::Switch => json!(sent == "1"),
        Kind::Text | Kind::Status(_) | Kind::Clock => json!(sent.trim()),
        Kind::Number | Kind::Time(_) => loose(sent),
        Kind::Pick(_) => loose(sent),
        Kind::Lines(Lines::Plain) => json!(lines_of(sent)),
        Kind::Repos => repos::config_repos(&repos::from_text(sent), &doc.raw["repos"]),
        Kind::Lines(Lines::Groups) => {
            let mut all = Map::new();
            for (name, logins) in groups_of(sent) {
                all.insert(name, json!(logins));
            }
            Value::Object(all)
        }
    };
    match part.key.strip_prefix("ui.") {
        Some(name) => doc.ui[name] = value,
        None => ConfigFile::put(
            &mut doc.raw,
            &part.key.split('.').collect::<Vec<_>>(),
            value,
        ),
    }
}
