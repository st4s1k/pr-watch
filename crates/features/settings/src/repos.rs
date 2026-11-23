//! Settings' repos as rows: a repo is a row (its Auto review switch, Short name, Host, Local folder and Auto-rebase
//! check). The form posts the rows one after the other (`repos.repo` starts each, `repos.rows` says the list is there),
//! and config.json keeps them as `repos[]`, a row keeping the keys the page does not show (its review settings, `me`).
use serde_json::{json, Map, Value};

/// The fields of a row in the order the form posts them, after `repos.repo`.
pub const FIELDS: [&str; 5] = ["auto_review", "name", "host", "folder", "rebase_check"];

#[derive(Clone, Default, PartialEq)]
pub struct Row {
    pub repo: String,
    /// Automatic review for this repo (on unless it is saved as `false`).
    pub review: bool,
    pub name: String,
    pub host: String,
    pub folder: String,
    pub rebase_check: String,
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or("").trim().to_string()
}

impl Row {
    /// The short name the repo has when none is given: the last part of `owner/name`.
    pub fn short(&self) -> String {
        if self.name.is_empty() {
            self.repo.rsplit('/').next().unwrap_or("").to_string()
        } else {
            self.name.clone()
        }
    }

    fn to_value(&self) -> Value {
        json!({"repo": self.repo, "on": self.review, "name": self.short(), "host": self.host,
            "folder": self.folder, "rebase_check": self.rebase_check})
    }
}

/// The saved repos as the page lists them, in config.json's order.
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
        })
        .collect()
}

/// The rows a form posted (`repos.*` pairs in page order); None when the list was not in the form.
pub fn posted(pairs: &[(String, String)]) -> Option<Vec<Row>> {
    let mut rows: Vec<Row> = Vec::new();
    let mut there = false;
    for (key, value) in pairs {
        let Some(name) = key.strip_prefix("repos.") else {
            continue;
        };
        let value = value.trim().to_string();
        match name {
            "rows" => there = true,
            "repo" => rows.push(Row {
                repo: value,
                review: true,
                ..Row::default()
            }),
            _ => {
                let (Some(row), Some(at)) =
                    (rows.last_mut(), FIELDS.iter().position(|f| *f == name))
                else {
                    continue;
                };
                match at {
                    0 => row.review = value == "1",
                    1 => row.name = value,
                    2 => row.host = value,
                    3 => row.folder = value,
                    _ => row.rebase_check = value,
                }
            }
        }
    }
    there.then_some(rows)
}

/// Rows as the one text a part holds (JSON).
pub fn to_text(rows: &[Row]) -> String {
    Value::Array(rows.iter().map(Row::to_value).collect()).to_string()
}

pub fn from_text(text: &str) -> Vec<Row> {
    serde_json::from_str::<Vec<Value>>(text)
        .unwrap_or_default()
        .iter()
        .map(|one| Row {
            repo: self::text(&one["repo"]),
            review: one["on"] != json!(false),
            name: self::text(&one["name"]),
            host: self::text(&one["host"]),
            folder: self::text(&one["folder"]),
            rebase_check: self::text(&one["rebase_check"]),
        })
        .collect()
}

/// What a text of rows means, to compare two: a short name left out is the repo's own.
pub fn canon(text: &str) -> String {
    to_text(&from_text(text))
}

/// `repos[]` for config.json: each row on top of the entry saved for its repo (its other keys stay), the keys of the
/// five fields written as the old Save wrote them (Save's checks leave out what is empty or the default).
pub fn config_repos(rows: &[Row], kept: &Value) -> Value {
    let kept = kept.as_array().cloned().unwrap_or_default();
    let entries: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut entry = kept
                .iter()
                .find(|entry| entry["repo"] == json!(row.repo))
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_else(Map::new);
            entry.insert("repo".into(), json!(row.repo));
            entry.insert("name".into(), json!(row.short()));
            entry.insert("host".into(), json!(row.host));
            entry.insert("folder".into(), json!(row.folder));
            entry.insert("auto_review".into(), json!(row.review));
            entry.insert("auto_rebase".into(), json!({"check": row.rebase_check}));
            Value::Object(entry)
        })
        .collect();
    json!(entries)
}
