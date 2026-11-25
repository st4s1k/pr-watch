use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::board::summary_code;
use crate::facts::text;
use crate::jira::asked;
use crate::words::Words;
use crate::Error;

pub fn session_name(id: &str, repo: &str) -> String {
    match repo {
        "" => id.to_string(),
        _ => format!("{id}-{repo}"),
    }
}

pub struct Names {
    pub own: String,
    pub due: String,
    pub repo: String,
    pub keys: BTreeMap<String, String>,
}

impl Names {
    pub fn of(
        repo: &str,
        shown: Option<(&str, Vec<&str>)>,
        listed: &[(&str, &str)],
        me: Option<&str>,
    ) -> Names {
        let ids: Vec<(&str, String)> = listed
            .iter()
            .map(|(key, title)| {
                let code = summary_code(title);
                (
                    *key,
                    if code.is_empty() {
                        key.to_string()
                    } else {
                        code
                    },
                )
            })
            .collect();
        let mut keys: BTreeMap<String, String> = ids
            .iter()
            .map(|(key, id)| (key.to_string(), session_name(id, repo)))
            .collect();
        let own = shown
            .as_ref()
            .map_or(String::new(), |(id, _)| session_name(id, repo));
        for key in shown.iter().flat_map(|(_, keys)| keys) {
            keys.insert(key.to_string(), own.clone());
        }
        let known = shown
            .iter()
            .map(|(id, _)| *id)
            .chain(ids.iter().map(|(_, id)| id.as_str()));
        let old = me.filter(|me| known.clone().any(|id| id == *me));
        let due = old
            .filter(|_| !repo.is_empty())
            .map_or(String::new(), |me| session_name(me, repo));
        Names {
            own,
            due,
            repo: repo.to_string(),
            keys,
        }
    }

    pub fn to_json(&self) -> Value {
        json!({"own": self.own, "due": self.due, "repo": self.repo, "keys": self.keys})
    }
}

fn key_at(rest: &str) -> Option<String> {
    let chars: Vec<char> = rest.to_ascii_uppercase().chars().collect();
    let len = Words::code_len(&chars, 0)?;
    let ends = !chars.get(len).copied().is_some_and(Words::is_word);
    ends.then(|| chars[..len].iter().collect())
}

fn typed_key(prompt: &str) -> Option<String> {
    let rest = prompt.trim_start().strip_prefix("/ticket-workflow")?;
    let rest = rest.strip_prefix(char::is_whitespace)?.trim_start();
    let after = rest.strip_prefix("start");
    match after.filter(|after| after.starts_with(char::is_whitespace)) {
        Some(after) => key_at(after.trim_start()),
        None => key_at(rest),
    }
}

fn start_key(prompt: &str) -> Option<String> {
    let rest = prompt.trim_start().strip_prefix("Use the ")?;
    let end = rest.find(char::is_whitespace).filter(|end| *end > 0)?;
    key_at(rest[end..].strip_prefix(" skill: let's work on ")?)
}

pub fn named(names: &Value, prompt: &str, source: Option<&str>) -> (String, bool) {
    let by_person = matches!(source, None | Some("") | Some("user"));
    let started = start_key(prompt);
    let typed = typed_key(prompt).filter(|_| by_person);
    let began = started.is_some();
    let repo = text(names, "repo");
    let Some(key) = typed.or(started).filter(|_| !repo.is_empty()) else {
        return (String::new(), began);
    };
    let name = names["keys"][&key]
        .as_str()
        .map_or_else(|| session_name(&key, &repo), String::from);
    (name, began)
}

pub(crate) fn word(ask: &str) -> Result<String, Error> {
    let ask = asked(ask)?;
    let (name, started) = named(&ask["names"], &text(&ask, "prompt"), ask["source"].as_str());
    Ok(format!("{}\n", json!({"name": name, "started": started})))
}

#[cfg(test)]
#[path = "tests/names.rs"]
mod tests;
