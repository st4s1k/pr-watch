use crate::AsksError;
use prw_store::chat::{Chat, ENDED};
use prw_store::store::{params, AsRx, Db, SqlError};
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

    pub fn all(conn: &impl AsRx) -> Vec<Value> {
        Self::all_checked(conn).unwrap_or_default()
    }

    fn all_checked(conn: &impl AsRx) -> Result<Vec<Value>, SqlError> {
        let rx = conn.as_rx();
        let all = || {
            rx.query_map("SELECT data FROM ticket_asks ORDER BY rowid", [], |row| {
                row.get::<_, String>(0)
            })
            .map(|rows| {
                rows.into_iter()
                    .filter_map(|data| serde_json::from_str(&data).ok())
                    .collect::<Vec<Value>>()
            })
        };
        rx.shelved("ticket_asks", all, Vec::clone)
            .unwrap_or_else(all)
    }

    pub fn get(conn: &impl AsRx, id: &str) -> Option<Value> {
        Self::get_checked(conn, id).ok().flatten()
    }

    pub fn get_checked(conn: &impl AsRx, id: &str) -> Result<Option<Value>, SqlError> {
        let all = Self::all_checked(conn)?;
        Ok(all.into_iter().find(|one| one["id"] == id))
    }

    fn put(conn: &mut Db, ask: &Value) -> Result<(), AsksError> {
        conn.write(|tx| {
            tx.exec(
                "INSERT INTO ticket_asks (id, data) VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET data = ?2",
                params![ask["id"].as_str().unwrap_or(""), ask.to_string()],
            )
        })?;
        Ok(())
    }

    pub fn reads(conn: &impl AsRx, ask: &Value) -> Value {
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

    pub fn listed(conn: &impl AsRx) -> Vec<Value> {
        Self::all(conn)
            .iter()
            .map(|one| Self::reads(conn, one))
            .filter(|one| Self::live(one) || (one["state"] == "created" && one["hidden"] != true))
            .collect()
    }

    pub fn waiting_for(conn: &impl AsRx, key: &str) -> Option<Value> {
        Self::all(conn)
            .iter()
            .map(|one| Self::reads(conn, one))
            .find(|one| Self::live(one) && one["key"] == key)
    }

    pub fn ask(
        conn: &mut Db,
        key: &str,
        story: &str,
        what: &str,
        why: &str,
        session: &str,
        now: i64,
    ) -> Result<(Value, bool), AsksError> {
        let (what, why) = (Self::line("--what", what)?, Self::line("--why", why)?);
        if let Some(mut found) = Self::all_checked(conn)?.into_iter().find(|one| {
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
        conn: &mut Db,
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

    pub fn dismiss(conn: &mut Db, id: &str) -> Option<Value> {
        Self::edit(conn, id, &["created"], |one| one["hidden"] = json!(true)).or_else(|| {
            Self::edit(conn, id, &Self::LIVE, |one| {
                one["state"] = json!("not needed");
            })
        })
    }

    pub fn withdraw(
        conn: &mut Db,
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

    pub fn waiting(conn: &impl AsRx, story: &str) -> String {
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

    pub fn needed(conn: &impl AsRx, key: &str) -> Option<String> {
        Self::waiting_for(conn, key).and_then(|one| one["what"].as_str().map(String::from))
    }
}

#[cfg(test)]
#[path = "tests/asks.rs"]
mod tests;
