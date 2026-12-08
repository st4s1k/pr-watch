use crate::AsksError;
use prw_store::chat::{Chat, ENDED};
use prw_store::store::{self, Connection};
use rusqlite::params;
use serde_json::{json, Value};
use std::fmt::Write as _;

const MAX_LINE: usize = 300;

pub struct Asks;

impl Asks {
    pub const LIVE: [&str; 2] = ["open", "chat"];

    fn line(name: &str, text: &str) -> Result<String, AsksError> {
        let text = text.trim();
        if text.contains('\n') || !(1..=MAX_LINE).contains(&text.chars().count()) {
            return Err(AsksError::Refused(format!(
                "{name} is one line of 1 to {MAX_LINE} characters"
            )));
        }
        Ok(text.to_string())
    }

    fn same(text: &str) -> String {
        text.to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn all(conn: &Connection) -> Vec<Value> {
        let Ok(mut query) = conn.prepare("SELECT data FROM ticket_asks ORDER BY rowid") else {
            return Vec::new();
        };
        query
            .query_map([], |row| row.get::<_, String>(0))
            .map(|rows| {
                rows.flatten()
                    .filter_map(|data| serde_json::from_str(&data).ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn get(conn: &Connection, id: &str) -> Option<Value> {
        Self::all(conn).into_iter().find(|one| one["id"] == id)
    }

    fn put(conn: &mut Connection, ask: &Value) -> Result<(), AsksError> {
        store::Store::write(conn, |tx| {
            tx.execute(
                "INSERT INTO ticket_asks (id, data) VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET data = ?2",
                params![ask["id"].as_str().unwrap_or(""), ask.to_string()],
            )
        })?;
        Ok(())
    }

    pub fn reads(conn: &Connection, ask: &Value) -> Value {
        let mut ask = ask.clone();
        if ask["state"] == "chat" {
            let ended = Chat::get(conn, ask["chat"].as_str().unwrap_or(""))
                .is_none_or(|chat| chat.state == ENDED);
            if ended {
                ask["state"] = json!("open");
            }
        }
        ask
    }

    fn live(ask: &Value) -> bool {
        Self::LIVE.contains(&ask["state"].as_str().unwrap_or(""))
    }

    pub fn listed(conn: &Connection) -> Vec<Value> {
        Self::all(conn)
            .iter()
            .map(|one| Self::reads(conn, one))
            .filter(|one| Self::live(one) || (one["state"] == "created" && one["hidden"] != true))
            .collect()
    }

    pub fn waiting_for(conn: &Connection, key: &str) -> Option<Value> {
        Self::all(conn)
            .iter()
            .map(|one| Self::reads(conn, one))
            .find(|one| Self::live(one) && one["key"] == key)
    }

    pub fn ask(
        conn: &mut Connection,
        key: &str,
        story: &str,
        what: &str,
        why: &str,
        session: &str,
        now: i64,
    ) -> Result<(Value, bool), AsksError> {
        let (what, why) = (Self::line("--what", what)?, Self::line("--why", why)?);
        if let Some(mut found) = Self::all(conn).into_iter().find(|one| {
            one["key"] == key
                && Self::live(one)
                && Self::same(one["what"].as_str().unwrap_or("")) == Self::same(&what)
        }) {
            found["count"] = json!(found["count"].as_i64().unwrap_or(1) + 1);
            Self::put(conn, &found)?;
            return Ok((found, true));
        }
        let id: String = {
            let mut bytes = [0u8; 4];
            getrandom::fill(&mut bytes)?;
            bytes.iter().fold(String::new(), |mut out, b| {
                let _ = write!(out, "{b:02x}");
                out
            })
        };
        let found = json!({"id": id, "key": key, "story": story, "what": what, "why": why, "session": session, "at": now,
            "count": 1, "state": "open", "chat": "", "how": "", "created": "", "told": false, "hidden": false});
        Self::put(conn, &found)?;
        Ok((found, false))
    }

    pub fn edit(
        conn: &mut Connection,
        id: &str,
        only: &[&str],
        change: impl FnOnce(&mut Value),
    ) -> Option<Value> {
        let mut found = Self::get(conn, id)?;
        if !only.is_empty() && !only.contains(&found["state"].as_str().unwrap_or("")) {
            return None;
        }
        change(&mut found);
        Self::put(conn, &found).ok()?;
        Some(found)
    }

    pub fn dismiss(conn: &mut Connection, id: &str) -> Option<Value> {
        Self::edit(conn, id, &["created"], |one| one["hidden"] = json!(true)).or_else(|| {
            Self::edit(conn, id, &Self::LIVE, |one| {
                one["state"] = json!("not needed");
            })
        })
    }

    pub fn withdraw(
        conn: &mut Connection,
        id: &str,
        story: &str,
        why: &str,
        by: &str,
        now: i64,
    ) -> Result<Value, AsksError> {
        let why = Self::line("--why", why)?;
        let found = Self::get(conn, id)
            .map(|one| Self::reads(conn, &one))
            .filter(Self::live)
            .ok_or_else(|| AsksError::NoAsk(id.to_string()))?;
        if found["story"] != story {
            return Err(AsksError::Refused(format!(
                "ask {id} is of {}, not of {story}: only its own story's sessions close it; it stays",
                found["story"].as_str().unwrap_or("")
            )));
        }
        Self::edit(conn, id, &[], |one| {
            one["state"] = json!("withdrawn");
            one["withdrawn"] = json!({"why": why, "by": by, "at": now});
        })
        .ok_or_else(|| AsksError::NoAsk(id.to_string()))
    }

    pub fn waiting(conn: &Connection, story: &str) -> String {
        let lines: Vec<String> = Self::listed(conn)
            .iter()
            .filter(|one| one["story"] == story && Self::live(one))
            .map(|one| {
                format!(
                    "{} · {}",
                    one["id"].as_str().unwrap_or(""),
                    one["what"].as_str().unwrap_or("")
                )
            })
            .collect();
        if lines.is_empty() {
            format!("No ask of {story} waits.")
        } else {
            lines.join("\n")
        }
    }

    pub fn needed(conn: &Connection, key: &str) -> Option<String> {
        Self::waiting_for(conn, key).and_then(|one| one["what"].as_str().map(String::from))
    }
}
