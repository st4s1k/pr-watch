use rusqlite::{params, OptionalExtension, Row};
use serde_json::{json, Value};
use std::fmt::Write as _;

use crate::store::{Connection, Store};
use crate::ChatError;
use prw_types::chatid::ChatId;
use prw_types::clock;

pub const ENDED: &str = "ended";
pub const CHAT: &str = "Chat";

#[derive(Clone, Debug)]
pub struct Chat {
    pub id: String,
    pub spec: String,
    pub args: Value,
    pub session: String,
    pub state: String,
    pub hold: String,
    pub at: i64,
    pub last: i64,
    pub seen: i64,
    pub model: String,
    pub effort: String,
    pub restart: bool,
}

const COLUMNS: &str =
    "id, spec, args, session, state, hold, at, last, seen, model, effort, restart";

fn read(row: &Row) -> rusqlite::Result<Chat> {
    let args: String = row.get(2)?;
    Ok(Chat {
        id: row.get(0)?,
        spec: row.get(1)?,
        args: serde_json::from_str(&args).unwrap_or_default(),
        session: row.get(3)?,
        state: row.get(4)?,
        hold: row.get(5)?,
        at: row.get(6)?,
        last: row.get(7)?,
        seen: row.get(8)?,
        model: row.get(9)?,
        effort: row.get(10)?,
        restart: row.get(11)?,
    })
}

impl Chat {
    pub fn get(conn: &Connection, id: &str) -> Option<Chat> {
        ChatId::parse(id)?;
        conn.query_row(
            &format!("SELECT {COLUMNS} FROM chats WHERE id = ?1"),
            [id],
            read,
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn all(conn: &Connection) -> Vec<Chat> {
        let Ok(mut query) = conn.prepare(&format!("SELECT {COLUMNS} FROM chats ORDER BY at, id"))
        else {
            return Vec::new();
        };
        query
            .query_map([], read)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    pub fn ticket(&self) -> Option<&str> {
        self.args["key"]
            .as_str()
            .filter(|_| !self.args["pr"].is_string() && self.args["question"].is_null())
    }

    pub fn card(&self) -> Option<&str> {
        self.args["pr"]
            .as_str()
            .or_else(|| self.args["key"].as_str())
    }

    pub fn find_open(conn: &Connection, args: &Value) -> Option<Chat> {
        let begun = args.as_object().is_some_and(|args| !args.is_empty());
        if !begun {
            return None;
        }
        Self::all(conn)
            .into_iter()
            .find(|chat| chat.args == *args && chat.state != ENDED)
    }

    pub fn for_session(conn: &Connection, session: &str) -> Option<Chat> {
        if session.is_empty() {
            return None;
        }
        conn.query_row(
            &format!(
                "SELECT {COLUMNS} FROM chats WHERE session = ?1 AND state != 'ended' ORDER BY at DESC, id LIMIT 1"
            ),
            [session],
            read,
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn open_record(conn: &mut Connection, args: &Value, now: i64) -> Result<Chat, ChatError> {
        if let Some(chat) = Self::find_open(conn, args) {
            return Ok(chat);
        }
        let id = new_id()?;
        Store::write(conn, |tx| {
            tx.execute(
                "INSERT INTO chats (id, spec, args, state, at, last) VALUES (?1, ?2, ?3, 'stopped', ?4, ?4)",
            params![id, CHAT, args.to_string(), now],
            )
        })?;
        Self::get(conn, &id).ok_or(ChatError::ChatNotKept)
    }

    pub fn set(
        conn: &mut Connection,
        id: &str,
        session: Option<&str>,
        state: &str,
        hold: &str,
    ) -> Result<(), ChatError> {
        Store::write(conn, |tx| {
            tx.execute(
                "UPDATE chats SET session = COALESCE(?2, session), state = ?3, hold = ?4 WHERE id = ?1",
                params![id, session, state, hold],
            )
        })?;
        Ok(())
    }

    pub fn choose(
        conn: &mut Connection,
        id: &str,
        model: &str,
        effort: &str,
        restart: bool,
    ) -> Result<(), ChatError> {
        Store::write(conn, |tx| {
            tx.execute(
                "UPDATE chats SET model = ?2, effort = ?3, restart = ?4 WHERE id = ?1",
                params![id, model, effort, restart],
            )
        })?;
        Ok(())
    }

    pub fn see(conn: &mut Connection, id: &str, n: i64) -> Result<i64, ChatError> {
        let last = Self::last_n(conn, id);
        Store::write(conn, |tx| {
            tx.execute(
                "UPDATE chats SET seen = MAX(seen, MIN(?2, ?3)) WHERE id = ?1",
                params![id, n, last],
            )
        })?;
        Ok(Self::get(conn, id).map_or(0, |chat| chat.seen))
    }
}

impl Chat {
    pub fn messages(conn: &Connection, id: &str, since: i64) -> Vec<Value> {
        let Ok(mut query) = conn.prepare(
            "SELECT n, at, who, kind, text, 0, fields FROM chat_messages WHERE chat = ?1 AND n > ?2 ORDER BY n",
        ) else {
            return Vec::new();
        };
        query
            .query_map(params![id, since], json_of)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    pub fn newest(conn: &Connection, id: &str, kind: &str) -> Option<Value> {
        Self::messages(conn, id, 0)
            .into_iter()
            .rfind(|one| one["kind"] == kind)
    }

    pub fn last_n(conn: &Connection, id: &str) -> i64 {
        conn.query_row(
            "SELECT COALESCE(MAX(n), 0) FROM chat_messages WHERE chat = ?1",
            [id],
            |row| row.get(0),
        )
        .unwrap_or(0)
    }

    pub fn add(
        conn: &mut Connection,
        id: &str,
        who: &str,
        kind: &str,
        text: &str,
        fields: &Value,
        now: i64,
    ) -> Result<i64, ChatError> {
        Store::write(conn, |tx| {
            if kind == "working" {
                tx.execute(
                    "DELETE FROM chat_messages WHERE chat = ?1 AND kind = 'working'",
                    [id],
                )?;
            }
            let n: i64 = tx.query_row(
                "SELECT COALESCE(MAX(n), 0) + 1 FROM chat_messages WHERE chat = ?1",
                [id],
                |row| row.get(0),
            )?;
            tx.execute(
                "INSERT INTO chat_messages (chat, n, at, who, kind, text, fields) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, n, now, who, kind, text, fields.to_string()],
            )
            ?;
            tx.execute("UPDATE chats SET last = ?2 WHERE id = ?1", params![id, now])?;
            Ok(n)
        })
    }

    pub fn status(conn: &mut Connection, id: &str, text: &str, now: i64) {
        let _ = Self::add(conn, id, "app", "status", text, &json!({}), now);
    }

    pub fn claim_undo(conn: &mut Connection, id: &str, n: i64) -> Option<String> {
        Store::write(conn, |tx| -> rusqlite::Result<Option<String>> {
            let fields: String = tx.query_row(
                "SELECT fields FROM chat_messages WHERE chat = ?1 AND n = ?2",
                params![id, n],
                |row| row.get(0),
            )?;
            let Ok(mut fields) = serde_json::from_str::<Value>(&fields) else {
                return Ok(None);
            };
            let Some(token) = fields["undo"]
                .as_str()
                .filter(|_| fields["undone"] != true)
                .map(str::to_string)
            else {
                return Ok(None);
            };
            fields["undone"] = json!(true);
            tx.execute(
                "UPDATE chat_messages SET fields = ?3 WHERE chat = ?1 AND n = ?2",
                params![id, n, fields.to_string()],
            )?;
            Ok(Some(token))
        })
        .ok()
        .flatten()
    }

    pub fn mark(conn: &mut Connection, id: &str, n: i64, name: &str, value: Value) {
        let _ = Store::write(conn, |tx| {
            let fields: Option<String> = tx
                .query_row(
                    "SELECT fields FROM chat_messages WHERE chat = ?1 AND n = ?2",
                    params![id, n],
                    |row| row.get(0),
                )
                .ok();
            let mut fields: Value = fields
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_else(|| json!({}));
            fields[name] = value;
            tx.execute(
                "UPDATE chat_messages SET fields = ?3 WHERE chat = ?1 AND n = ?2",
                params![id, n, fields.to_string()],
            )
        });
    }
}

fn new_id() -> Result<String, ChatError> {
    let mut bytes = [0u8; 4];
    getrandom::fill(&mut bytes).map_err(ChatError::ChatId)?;
    Ok(bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    }))
}

fn json_of(row: &Row) -> rusqlite::Result<Value> {
    let fields: String = row.get(6)?;
    Ok(json!({
        "n": row.get::<_, i64>(0)?, "at": clock::stamp(row.get(1)?), "who": row.get::<_, String>(2)?,
        "kind": row.get::<_, String>(3)?, "text": row.get::<_, String>(4)?,
        "fields": serde_json::from_str::<Value>(&fields).unwrap_or_else(|_| json!({})),
    }))
}

#[cfg(test)]
#[path = "tests/chat.rs"]
mod tests;
