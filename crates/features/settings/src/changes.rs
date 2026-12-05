use std::ops::Deref;

use serde_json::{json, Value};

use crate::defaults::Defaults;
use crate::file::ConfigFile;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub key: String,
    pub old: Value,
    pub new: Value,
}

pub struct Changes(Vec<Change>);

impl Deref for Changes {
    type Target = Vec<Change>;

    fn deref(&self) -> &Vec<Change> {
        &self.0
    }
}

impl Changes {
    pub fn between(old: &Value, new: &Value) -> Self {
        let (before, after) = (
            Defaults::expanded(&ConfigFile::moved(old)),
            Defaults::expanded(&ConfigFile::moved(new)),
        );
        let mut found = Vec::new();
        Self::walk(&before, &after, "", &mut found);
        let by_repo = |config: &Value| -> Vec<(String, Value)> {
            config["repos"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|repo| Some((repo["repo"].as_str()?.to_string(), repo.clone())))
                .collect()
        };
        let (olds, news) = (by_repo(old), by_repo(new));
        let name = |repo: &Value| {
            repo["name"].as_str().map_or_else(
                || {
                    repo["repo"]
                        .as_str()
                        .unwrap_or("")
                        .rsplit('/')
                        .next()
                        .unwrap_or("")
                        .to_string()
                },
                String::from,
            )
        };
        let mut all: Vec<&String> = olds.iter().chain(&news).map(|(full, _)| full).collect();
        all.sort_by_key(|full| {
            name(
                &news
                    .iter()
                    .chain(&olds)
                    .find(|(f, _)| f == *full)
                    .map(|(_, r)| r.clone())
                    .unwrap_or_default(),
            )
        });
        all.dedup();
        for full in all {
            let (one, two) = (
                olds.iter().find(|(f, _)| f == full),
                news.iter().find(|(f, _)| f == full),
            );
            match (one, two) {
                (Some((_, one)), Some((_, two))) => {
                    let mut keys: Vec<&String> = one
                        .as_object()
                        .into_iter()
                        .chain(two.as_object())
                        .flat_map(|m| m.keys())
                        .collect();
                    keys.sort();
                    keys.dedup();
                    for key in keys
                        .into_iter()
                        .filter(|key| one[key.as_str()] != two[key.as_str()])
                    {
                        found.push(Change {
                            key: format!("repos.{}.{key}", name(two)),
                            old: one[key.as_str()].clone(),
                            new: two[key.as_str()].clone(),
                        });
                    }
                }
                (Some((_, one)), None) => found.push(Change {
                    key: format!("repos.{} removed", name(one)),
                    old: Value::Null,
                    new: Value::Null,
                }),
                (None, Some((_, two))) => found.push(Change {
                    key: format!("repos.{} added", name(two)),
                    old: Value::Null,
                    new: Value::Null,
                }),
                (None, None) => {}
            }
        }
        Self(found)
    }

    pub(crate) fn said(&self) -> String {
        self.iter()
            .map(|change| Self::text_of(&change.key, &change.old, &change.new))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn text_of(key: &str, old: &Value, new: &Value) -> String {
        if key.ends_with(" added") || key.ends_with(" removed") {
            return key.into();
        }
        let shown = |value: &Value| {
            let text = match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            if text.chars().count() <= 40 {
                text
            } else {
                format!("{}…", text.chars().take(39).collect::<String>())
            }
        };
        format!("{key}: {} → {}", shown(old), shown(new))
    }

    fn walk(one: &Value, two: &Value, path: &str, found: &mut Vec<Change>) {
        let mut keys: Vec<&String> = one
            .as_object()
            .into_iter()
            .chain(two.as_object())
            .flat_map(|m| m.keys())
            .collect();
        keys.sort();
        keys.dedup();
        for key in keys {
            if key == "repos" && path.is_empty() {
                continue;
            }
            let (a, b) = (&one[key.as_str()], &two[key.as_str()]);
            if a.is_object() && b.is_object() {
                Self::walk(a, b, &format!("{path}{key}."), found);
            } else if a != b {
                found.push(Change {
                    key: format!("{path}{key}"),
                    old: a.clone(),
                    new: b.clone(),
                });
            }
        }
    }

    pub fn rows(&self) -> Vec<Value> {
        self.iter()
            .map(|change| json!({"key": change.key, "now": change.old, "back": change.new}))
            .collect()
    }
}
