use rusqlite::{params, OptionalExtension, Row};
use serde_json::{json, Value};

use crate::store::{Connection, Store};
use crate::{clock, ChatError};

pub const ENDED: &str = "ended";
pub const CHAT: &str = "Chat";

#[derive(Clone, Debug)]
pub struct Chat {
    pub id: String,
    pub spec: String,
    pub args: Value,
    /// The id of its session's record; empty before one started.
    pub session: String,
    /// started, stopped (no session now; the next message starts one) or ended.
    pub state: String,
    pub hold: String,
    pub at: i64,
    pub last: i64,
    pub seen: i64,
}

const COLUMNS: &str = "id, spec, args, session, state, hold, at, last, seen";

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
    })
}

/// The record.
impl Chat {
    /// Eight hex digits, as a chat's id is.
    pub fn is_id(text: &str) -> bool {
        text.len() == 8
            && text
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    }

    pub fn get(conn: &Connection, id: &str) -> Option<Chat> {
        if !Self::is_id(id) {
            return None;
        }
        conn.query_row(
            &format!("SELECT {COLUMNS} FROM chats WHERE id = ?1"),
            [id],
            read,
        )
        .optional()
        .ok()
        .flatten()
    }

    /// Every chat, oldest first.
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
            .filter(|_| !self.args["pr"].is_string())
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
        let tx = Store::write(conn)?;
        tx.execute(
            "INSERT INTO chats (id, spec, args, state, at, last) VALUES (?1, ?2, ?3, 'stopped', ?4, ?4)",
            params![id, CHAT, args.to_string(), now],
        )
        ?;
        tx.commit()?;
        Self::get(conn, &id).ok_or(ChatError::ChatNotKept)
    }

    /// The chat's session and state (and hold) changed.
    pub fn set(
        conn: &mut Connection,
        id: &str,
        session: Option<&str>,
        state: &str,
        hold: &str,
    ) -> Result<(), ChatError> {
        let tx = Store::write(conn)?;
        tx.execute(
            "UPDATE chats SET session = COALESCE(?2, session), state = ?3, hold = ?4 WHERE id = ?1",
            params![id, session, state, hold],
        )?;
        Ok(tx.commit()?)
    }

    /// The seen mark raised to message `n`: never past the last message, never lower.
    pub fn see(conn: &mut Connection, id: &str, n: i64) -> Result<i64, ChatError> {
        let last = Self::last_n(conn, id);
        let tx = Store::write(conn)?;
        tx.execute(
            "UPDATE chats SET seen = MAX(seen, MIN(?2, ?3)) WHERE id = ?1",
            params![id, n, last],
        )?;
        tx.commit()?;
        Ok(Self::get(conn, id).map_or(0, |chat| chat.seen))
    }
}

/// The thread.
impl Chat {
    /// The messages after number `since`, oldest first.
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

    /// The newest message of `kind`, if the chat has one.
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

    /// One message at the thread's end (`who`: you, session or app); the chat's last time moves with it. Returns its
    /// number.
    pub fn add(
        conn: &mut Connection,
        id: &str,
        who: &str,
        kind: &str,
        text: &str,
        fields: &Value,
        now: i64,
    ) -> Result<i64, ChatError> {
        let tx = Store::write(conn)?;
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
        tx.commit()?;
        Ok(n)
    }

    /// One status line of the app at the thread's end; a line that cannot be kept is lost, as nothing waits for it.
    pub fn status(conn: &mut Connection, id: &str, text: &str, now: i64) {
        let _ = Self::add(conn, id, "app", "status", text, &json!({}), now);
    }

    /// The undo token of message `n`, taken: the message is marked undone in the same step, so a second press finds
    /// nothing.
    pub fn claim_undo(conn: &mut Connection, id: &str, n: i64) -> Option<String> {
        let tx = Store::write(conn).ok()?;
        let fields: String = tx
            .query_row(
                "SELECT fields FROM chat_messages WHERE chat = ?1 AND n = ?2",
                params![id, n],
                |row| row.get(0),
            )
            .ok()?;
        let mut fields: Value = serde_json::from_str(&fields).ok()?;
        let token = fields["undo"]
            .as_str()
            .filter(|_| fields["undone"] != true)?
            .to_string();
        fields["undone"] = json!(true);
        tx.execute(
            "UPDATE chat_messages SET fields = ?3 WHERE chat = ?1 AND n = ?2",
            params![id, n, fields.to_string()],
        )
        .ok()?;
        tx.commit().ok()?;
        Some(token)
    }

    /// Field `name` of message `n` set (a send that did not arrive: `sent` false).
    pub fn mark(conn: &mut Connection, id: &str, n: i64, name: &str, value: Value) {
        let Ok(tx) = Store::write(conn) else {
            return;
        };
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
        let _ = tx.execute(
            "UPDATE chat_messages SET fields = ?3 WHERE chat = ?1 AND n = ?2",
            params![id, n, fields.to_string()],
        );
        let _ = tx.commit();
    }
}

fn new_id() -> Result<String, ChatError> {
    let mut bytes = [0u8; 4];
    getrandom::fill(&mut bytes).map_err(ChatError::ChatId)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// A message as the page reads it.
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
