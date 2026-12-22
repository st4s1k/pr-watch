use std::fmt::Display;

use prw_core::jira::ticket::Comment;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::TicketBoard;
use prw_store::store::Db;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::read;
use crate::read::Read;

const CANT: &str = "Can't read Jira comments";

pub struct Comments<'a> {
    pub key: &'a str,
    pub board: Result<&'a dyn TicketBoard, SignedOut>,
}

impl Comments<'_> {
    fn keys_of(root: TicketKey, read: &Value) -> Vec<TicketKey> {
        let key = root.as_str().to_string();
        let mut keys = vec![root];
        keys.extend(
            read::all(read)
                .into_iter()
                .filter(|row| row["parent"]["key"] == key.as_str())
                .filter_map(|row| row["key"].as_str()?.parse().ok()),
        );
        keys
    }

    pub fn listed(&self, conn: &Db) -> (u16, Value) {
        let Ok(root) = self.key.parse::<TicketKey>() else {
            return (
                400,
                json!({"ok": false, "message": "That is not a Jira key."}),
            );
        };
        let board = match &self.board {
            Ok(board) => *board,
            Err(out) => return Self::unread(out),
        };
        let mut rows: Vec<Value> = Vec::new();
        let site = board.site();
        for one in Self::keys_of(root, &Read::kept(conn)) {
            match board.comments(&one) {
                Ok(found) => {
                    for comment in found {
                        rows.push(Self::row(&site, one.as_str(), &comment));
                    }
                }
                Err(fail) => return Self::unread(&fail),
            }
        }
        rows.sort_by(|a, b| a["full"].as_str().cmp(&b["full"].as_str()));
        (200, json!({"ok": true, "rows": rows}))
    }

    fn unread(why: &dyn Display) -> (u16, Value) {
        (
            200,
            json!({"ok": false, "message": format!("{CANT}: {why}")}),
        )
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
