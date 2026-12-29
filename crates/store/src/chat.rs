use crate::store::{params, AsRx, Db, Row, SqlResult};
use crate::ChatError;
use prw_core::log::OrLog;
use prw_types::chatid::ChatId;
use prw_types::clock;
use serde_json::{json, Value};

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

fn read(row: &Row) -> SqlResult<Chat> {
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
    pub fn get(conn: &impl AsRx, id: &str) -> Option<Chat> {
        ChatId::parse(id)?;
        conn.as_rx()
            .query_opt(
                &format!("SELECT {COLUMNS} FROM chats WHERE id = ?1"),
                [id],
                read,
            )
            .ok()
            .flatten()
    }

    pub fn all(conn: &impl AsRx) -> Result<Vec<Chat>, ChatError> {
        Ok(conn.as_rx().query_map(
            &format!("SELECT {COLUMNS} FROM chats ORDER BY at, id"),
            [],
            read,
        )?)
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

    pub fn find_open(conn: &impl AsRx, args: &Value) -> Result<Option<Chat>, ChatError> {
        let begun = args.as_object().is_some_and(|args| !args.is_empty());
        if !begun {
            return Ok(None);
        }
        Ok(Self::all(conn)?
            .into_iter()
            .find(|chat| chat.args == *args && chat.state != ENDED))
    }

    pub fn find_open_pr(conn: &impl AsRx, pr: &str) -> Result<Option<Chat>, ChatError> {
        if pr.is_empty() {
            return Ok(None);
        }
        Ok(Self::all(conn)?
            .into_iter()
            .find(|chat| chat.args["pr"].as_str() == Some(pr) && chat.state != ENDED))
    }

    pub fn for_session(conn: &impl AsRx, session: &str) -> Option<Chat> {
        if session.is_empty() {
            return None;
        }
        conn.as_rx()
            .query_opt(
                &format!(
                    "SELECT {COLUMNS} FROM chats WHERE session = ?1 AND state != 'ended' ORDER BY at DESC, id LIMIT 1"
                ),
                [session],
                read,
            )
            .ok()
            .flatten()
    }

    pub fn open_record(conn: &mut Db, args: &Value, now: i64) -> Result<Chat, ChatError> {
        if let Some(chat) = Self::find_open(conn, args)? {
            return Ok(chat);
        }
        let id = new_id()?;
        conn.write(|tx| {
            tx.exec(
                "INSERT INTO chats (id, spec, args, state, at, last) VALUES (?1, ?2, ?3, 'stopped', ?4, ?4)",
                params![id, CHAT, args.to_string(), now],
            )
        })?;
        Self::get(conn, &id).ok_or(ChatError::ChatNotKept)
    }

    pub fn set(
        conn: &mut Db,
        id: &str,
        session: Option<&str>,
        state: &str,
        hold: &str,
    ) -> Result<(), ChatError> {
        conn.write(|tx| {
            tx.exec(
                "UPDATE chats SET session = COALESCE(?2, session), state = ?3, hold = ?4 WHERE id = ?1",
                params![id, session, state, hold],
            )
        })?;
        Ok(())
    }

    pub fn choose(
        conn: &mut Db,
        id: &str,
        model: &str,
        effort: &str,
        restart: bool,
    ) -> Result<(), ChatError> {
        conn.write(|tx| {
            tx.exec(
                "UPDATE chats SET model = ?2, effort = ?3, restart = ?4 WHERE id = ?1",
                params![id, model, effort, restart],
            )
        })?;
        Ok(())
    }

    pub fn see(conn: &mut Db, id: &str, n: i64) -> Result<i64, ChatError> {
        conn.write(|tx| {
            let last = Self::last_n(tx, id);
            tx.exec(
                "UPDATE chats SET seen = MAX(seen, MIN(?2, ?3)) WHERE id = ?1",
                params![id, n, last],
            )
        })?;
        Ok(Self::get(conn, id).map_or(0, |chat| chat.seen))
    }
}

impl Chat {
    pub fn messages(conn: &impl AsRx, id: &str, since: i64) -> Vec<Value> {
        conn.as_rx()
            .query_map(
                "SELECT n, at, who, kind, text, 0, fields FROM chat_messages WHERE chat = ?1 AND n > ?2 ORDER BY n",
                params![id, since],
                json_of,
            )
            .unwrap_or_default()
    }

    pub fn newest(conn: &impl AsRx, id: &str, kind: &str) -> Option<Value> {
        Self::messages(conn, id, 0)
            .into_iter()
            .rfind(|one| one["kind"] == kind)
    }

    pub fn last_n(conn: &impl AsRx, id: &str) -> i64 {
        conn.as_rx()
            .query_row(
                "SELECT COALESCE(MAX(n), 0) FROM chat_messages WHERE chat = ?1",
                [id],
                |row| row.get(0),
            )
            .unwrap_or(0)
    }

    pub fn add(
        conn: &mut Db,
        id: &str,
        who: &str,
        kind: &str,
        text: &str,
        fields: &Value,
        now: i64,
    ) -> Result<i64, ChatError> {
        conn.write(|tx| {
            if kind == "working" {
                tx.exec(
                    "DELETE FROM chat_messages WHERE chat = ?1 AND kind = 'working'",
                    [id],
                )?;
            }
            let n: i64 = tx.query_row(
                "SELECT COALESCE(MAX(n), 0) + 1 FROM chat_messages WHERE chat = ?1",
                [id],
                |row| row.get(0),
            )?;
            tx.exec(
                "INSERT INTO chat_messages (chat, n, at, who, kind, text, fields) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, n, now, who, kind, text, fields.to_string()],
            )?;
            tx.exec("UPDATE chats SET last = ?2 WHERE id = ?1", params![id, now])?;
            Ok(n)
        })
    }

    pub fn status(conn: &mut Db, id: &str, text: &str, now: i64) {
        Self::add(conn, id, "app", "status", text, &json!({}), now).or_log("chat status");
    }

    pub fn claim_undo(conn: &mut Db, id: &str, n: i64) -> Result<Option<String>, ChatError> {
        conn.write(|tx| -> Result<Option<String>, ChatError> {
            let Some(fields) = tx.query_opt(
                "SELECT fields FROM chat_messages WHERE chat = ?1 AND n = ?2",
                params![id, n],
                |row| row.get::<_, String>(0),
            )?
            else {
                return Ok(None);
            };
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
            tx.exec(
                "UPDATE chat_messages SET fields = ?3 WHERE chat = ?1 AND n = ?2",
                params![id, n, fields.to_string()],
            )?;
            Ok(Some(token))
        })
    }

    pub fn mark(conn: &mut Db, id: &str, n: i64, name: &str, value: Value) {
        conn.write(|tx| {
            let fields: Option<String> = tx.query_opt(
                "SELECT fields FROM chat_messages WHERE chat = ?1 AND n = ?2",
                params![id, n],
                |row| row.get(0),
            )?;
            let mut fields: Value = fields
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_else(|| json!({}));
            fields[name] = value;
            tx.exec(
                "UPDATE chat_messages SET fields = ?3 WHERE chat = ?1 AND n = ?2",
                params![id, n, fields.to_string()],
            )
        })
        .or_log("mark chat message");
    }
}

fn new_id() -> Result<String, ChatError> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut bytes = [0u8; 4];
    getrandom::fill(&mut bytes).map_err(ChatError::ChatId)?;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    Ok(out)
}

fn json_of(row: &Row) -> SqlResult<Value> {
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
