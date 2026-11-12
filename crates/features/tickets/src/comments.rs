//! The Jira comments of a story's opened card on My tickets: everyone's comments on the story and on each of its
//! subtasks, oldest first, each with the link to it and the body in Jira's own format. Read only; a Jira that does not
//! answer is said in the part, not in Errors.
use prw_core::jira::Jira;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::read;

const CANT: &str = "Can't read Jira comments";

/// `key` and every subtask of the story it heads in the kept read, yours and theirs.
fn keys_of(read: &Value, key: &str) -> Vec<String> {
    let mut keys = vec![key.to_string()];
    keys.extend(
        read::all(read)
            .into_iter()
            .filter(|row| row["parent"]["key"] == key)
            .filter_map(|row| row["key"].as_str().map(String::from)),
    );
    keys
}

fn valid(key: &str) -> bool {
    key.split_once('-').is_some_and(|(project, number)| {
        !project.is_empty()
            && project
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !number.is_empty()
            && number.chars().all(|c| c.is_ascii_digit())
    })
}

/// (status, answer) of GET /api/tickets/comments?key=: {"ok": true, "rows"}, each {"key", "id", "who", "when", "body",
/// "url"} (a reply also "parent", the id it replies to); {"ok": false, "message"} when Jira cannot be read; 400 for no Jira key.
pub fn listed(state_dir: &StateDir, conn: &Connection, key: &str) -> (u16, Value) {
    if !valid(key) {
        return (
            400,
            json!({"ok": false, "message": "That is not a Jira key."}),
        );
    }
    let jira = match Jira::open(state_dir) {
        Ok(jira) => jira,
        Err(_) => {
            return (
                200,
                json!({"ok": false, "message": format!("{CANT}: no Jira login")}),
            )
        }
    };
    let mut rows: Vec<Value> = Vec::new();
    for one in keys_of(&read::kept(conn), key) {
        match prw_jira::comments(&jira, &one) {
            Ok(found) => {
                for comment in found {
                    rows.push(row(jira.site(), &one, &comment));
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

/// One comment of `key` as a row; `parent` (the id it replies to) only on a reply.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_carries_its_parent_and_a_first_comment_none() {
        let reply = row("https://j", "A-1", &json!({"id": "8", "parentId": "7"}));
        assert_eq!(reply["parent"], "7");
        let numeric = row("https://j", "A-1", &json!({"id": "8", "parentId": 7}));
        assert_eq!(numeric["parent"], "7");
        let first = row("https://j", "A-1", &json!({"id": "7"}));
        assert!(first.get("parent").is_none());
    }
}
