use serde_json::{json, Map, Value};

pub const FIELDS: [&str; 5] = ["auto_review", "name", "host", "folder", "rebase_check"];

#[derive(Clone, Default, PartialEq)]
pub struct Row {
    pub repo: String,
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

pub fn canon(text: &str) -> String {
    to_text(&from_text(text))
}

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
