use crate::chat::{Chat, ENDED};
use crate::store::{AsRx, SqlError};
use prw_core::log;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub struct TicketAsks;

impl TicketAsks {
    pub fn all_checked(conn: &impl AsRx) -> Result<Vec<Value>, SqlError> {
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

    pub fn is_open(conn: &impl AsRx, ask: &Value) -> bool {
        match ask["state"].as_str().unwrap_or("") {
            "open" => true,
            "chat" => Chat::get(conn, ask["chat"].as_str().unwrap_or(""))
                .is_none_or(|chat| chat.state == ENDED),
            _ => false,
        }
    }

    pub fn reads(conn: &impl AsRx, ask: &Value) -> Value {
        let mut ask = ask.clone();
        if ask["state"] == "chat" && Self::is_open(conn, &ask) {
            ask["state"] = json!("open");
        }
        ask
    }

    pub fn open_states(conn: &impl AsRx) -> BTreeMap<String, bool> {
        let rows = match Self::all_checked(conn) {
            Ok(rows) => rows,
            Err(why) => {
                log::action(&format!("ticket asks open states: {why}"));
                return BTreeMap::new();
            }
        };
        rows.into_iter()
            .filter_map(|ask| {
                let id = ask["id"].as_str().filter(|id| !id.is_empty())?.to_string();
                let open = Self::is_open(conn, &ask);
                Some((id, open))
            })
            .collect()
    }
}
