use prw_core::environment::Environment;
use serde_json::{json, Value};

#[derive(Clone, Default, PartialEq)]
pub struct Row {
    pub repo: String,
    pub review: bool,
    pub name: String,
    pub host: String,
    pub folder: String,
    pub rebase_check: String,
    pub environments: String,
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or("").trim().to_string()
}

impl Row {
    pub fn short(&self) -> String {
        if self.name.is_empty() {
            short_of(&self.repo)
        } else {
            self.name.clone()
        }
    }
}

pub fn listed(raw: &Value) -> Vec<Row> {
    raw["repos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry.is_object())
        .map(|entry| Row {
            repo: text(&entry["repo"]),
            review: entry["auto_review"] != json!(false),
            name: text(&entry["name"]),
            host: text(&entry["host"]),
            folder: text(&entry["folder"]),
            rebase_check: text(&entry["auto_rebase"]["check"]),
            environments: entry["environments"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Environment::of)
                .map(|one| one.line())
                .collect::<Vec<_>>()
                .join("\n"),
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RepoKey {
    pub host: String,
    pub repo: String,
}

impl RepoKey {
    pub fn of(host: &str, repo: &str) -> Self {
        let host = host.trim().to_lowercase();
        Self {
            host: if host.is_empty() {
                DEFAULT_HOST.into()
            } else {
                host
            },
            repo: repo.trim().to_lowercase(),
        }
    }

    pub fn of_entry(entry: &Value, config: &Value) -> Option<Self> {
        let repo = text(&entry["repo"]);
        (!repo.is_empty()).then(|| Self::of(&host_of(entry, &default_host(config)), &repo))
    }
}

const DEFAULT_HOST: &str = "github.com";

pub fn short_of(repo: &str) -> String {
    repo.trim().rsplit('/').next().unwrap_or("").to_string()
}

pub fn shown_name(entry: &Value) -> String {
    Some(text(&entry["name"]))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| short_of(&text(&entry["repo"])))
}

pub fn default_host(config: &Value) -> String {
    Some(text(&config["github_host"]))
        .filter(|host| !host.is_empty())
        .unwrap_or_else(|| DEFAULT_HOST.into())
}

pub fn host_of(entry: &Value, fallback: &str) -> String {
    Some(text(&entry["host"]))
        .filter(|host| !host.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

pub fn matches_host(entry: &Value, fallback: &str, given: &str) -> bool {
    let given = given.trim().to_lowercase();
    let full = text(&entry["repo"]).to_lowercase();
    !given.is_empty()
        && (given == shown_name(entry).to_lowercase()
            || given == full
            || given == format!("{}/{full}", host_of(entry, fallback).to_lowercase()))
}

pub fn matches(entry: &Value, config: &Value, given: &str) -> bool {
    matches_host(entry, &default_host(config), given)
}

pub fn find<'a>(config: &'a Value, given: &str) -> Option<&'a Value> {
    let fallback = default_host(config);
    config["repos"]
        .as_array()?
        .iter()
        .find(|entry| matches_host(entry, &fallback, given))
}

pub fn find_mut<'a>(config: &'a mut Value, given: &str) -> Option<&'a mut Value> {
    let fallback = default_host(config);
    config["repos"]
        .as_array_mut()?
        .iter_mut()
        .find(|entry| matches_host(entry, &fallback, given))
}

#[cfg(test)]
#[path = "tests/repos.rs"]
mod tests;
