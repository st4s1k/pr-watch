use prw_core::jira::Jira;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::read;
use crate::read::Read;

const CANT: &str = "Can't read Jira comments";

pub struct Comments<'a> {
    pub state_dir: &'a StateDir,
    pub key: &'a str,
}

impl Comments<'_> {
    fn keys_of(&self, read: &Value) -> Vec<String> {
        let key = self.key;
        let mut keys = vec![key.to_string()];
        keys.extend(
            read::all(read)
                .into_iter()
                .filter(|row| row["parent"]["key"] == key)
                .filter_map(|row| row["key"].as_str().map(String::from)),
        );
        keys
    }

    fn valid(&self) -> bool {
        self.key.split_once('-').is_some_and(|(project, number)| {
            !project.is_empty()
                && project
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !number.is_empty()
                && number.chars().all(|c| c.is_ascii_digit())
        })
    }

    pub fn listed(&self, conn: &Connection) -> (u16, Value) {
        if !self.valid() {
            return (
                400,
                json!({"ok": false, "message": "That is not a Jira key."}),
            );
        }
        let jira = match Jira::open(self.state_dir) {
            Ok(jira) => jira,
            Err(_) => {
                return (
                    200,
                    json!({"ok": false, "message": format!("{CANT}: no Jira login")}),
                )
            }
        };
        let mut rows: Vec<Value> = Vec::new();
        for one in self.keys_of(&Read::kept(conn)) {
            match prw_jira::Issue::of(&jira, &one).comments() {
                Ok(found) => {
                    for comment in found {
                        rows.push(Self::row(jira.site(), &one, &comment));
                    }
                }
                Err(fail) => {
                    return (
                        200,
                        json!({"ok": false, "message": format!("{CANT}: {fail}")}),
                    )
                }
            }
        }
        rows.sort_by(|a, b| a["full"].as_str().cmp(&b["full"].as_str()));
        (200, json!({"ok": true, "rows": rows}))
    }

    fn row(site: &str, key: &str, comment: &Value) -> Value {
        let id = comment["id"].as_str().unwrap_or("");
        let mut row = json!({"key": key, "id": id,
            "who": comment["author"]["displayName"].as_str().unwrap_or("Someone"),
            "full": comment["created"].as_str().unwrap_or(""), "ago": "", "body": comment["body"],
            "url": format!("{site}/browse/{key}?focusedCommentId={id}")});
        if let Some(parent) = prw_jira::parent_of(comment) {
            row["parent"] = json!(parent);
        }
        row
    }
}

#[cfg(test)]
#[path = "tests/comments.rs"]
mod tests;
