use prw_core::jira::ticket::Comment;
use prw_core::store::Connection;
use prw_core::ticketboard::TicketBoard;
use serde_json::{json, Value};

use crate::read;
use crate::read::Read;

const CANT: &str = "Can't read Jira comments";

pub struct Comments<'a> {
    pub key: &'a str,
    pub board: Option<&'a dyn TicketBoard>,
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
        let Some(board) = self.board else {
            return (
                200,
                json!({"ok": false, "message": format!("{CANT}: no Jira login")}),
            );
        };
        let mut rows: Vec<Value> = Vec::new();
        let site = board.site();
        for one in self.keys_of(&Read::kept(conn)) {
            match board.comments(&one) {
                Ok(found) => {
                    for comment in found {
                        rows.push(Self::row(&site, &one, &comment));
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

    fn row(site: &str, key: &str, comment: &Comment) -> Value {
        let who = if comment.author.display_name.is_empty() {
            "Someone"
        } else {
            &comment.author.display_name
        };
        let mut row = json!({
            "key": key,
            "id": comment.id,
            "who": who,
            "full": comment.created,
            "ago": "",
            "body": comment.body,
            "url": format!("{site}/browse/{key}?focusedCommentId={}", comment.id)
        });
        if let Some(parent) = &comment.parent_id {
            row["parent"] = json!(parent);
        }
        row
    }
}

#[cfg(test)]
#[path = "tests/comments.rs"]
mod tests;
