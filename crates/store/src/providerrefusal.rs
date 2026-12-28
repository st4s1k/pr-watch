use serde_json::{json, Value};

use crate::keep;
use crate::store::Db;
use prw_types::failure::Failure;

const NOTE: &str = "provider-refused";

pub struct ProviderRefusal;

impl ProviderRefusal {
    pub fn record(
        conn: &Db,
        cli_word: &str,
        why: &str,
        account: Option<&str>,
        now: i64,
    ) -> Result<(), Failure> {
        let value = json!({
            "why": why,
            "account": account.unwrap_or(""),
            "at": now,
        })
        .to_string();
        keep::Keep::on(conn).note_put(NOTE, cli_word, &value)
    }

    pub fn active(
        conn: &Db,
        cli_word: &str,
        current_account: Option<&str>,
    ) -> Result<Option<String>, Failure> {
        let Some(raw) = keep::Keep::on(conn).note_get(NOTE, cli_word)? else {
            return Ok(None);
        };
        let (why, stored_account) = match serde_json::from_str::<Value>(&raw) {
            Ok(val) => (
                val["why"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&raw)
                    .to_string(),
                val["account"].as_str().unwrap_or("").to_string(),
            ),
            Err(_) => (raw, String::new()),
        };
        if !stored_account.is_empty()
            && current_account.is_some_and(|cur| !cur.is_empty() && cur != stored_account)
        {
            keep::Keep::on(conn).note_del(NOTE, cli_word)?;
            return Ok(None);
        }
        Ok(Some(why))
    }

    pub fn clear(conn: &Db, cli_word: &str) -> Result<bool, Failure> {
        let keep = keep::Keep::on(conn);
        if keep.note_get(NOTE, cli_word)?.is_some() {
            keep.note_del(NOTE, cli_word)?;
            return Ok(true);
        }
        Ok(false)
    }
}
