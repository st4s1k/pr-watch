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
            self.repo.rsplit('/').next().unwrap_or("").to_string()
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
