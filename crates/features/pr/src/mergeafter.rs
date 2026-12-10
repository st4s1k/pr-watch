use prw_store::keep::Keep;
use prw_store::store::Connection;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

use crate::mergeafterread::MergeAfterRead;
use crate::picture::Picture;

const KIND: &str = "merge-after";

pub struct MergeAfter;

impl MergeAfter {
    fn under(pr: &str) -> String {
        format!("{pr}/")
    }

    pub fn of(conn: &Connection, pr: &str) -> Vec<Value> {
        Keep::on(conn)
            .notes_under(KIND, &Self::under(pr))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(_, key)| Self::shown(conn, &key))
            .collect()
    }

    fn shown(conn: &Connection, key: &str) -> Option<Value> {
        if key.parse::<PrKey>().is_err() {
            return Some(MergeAfterRead::shown(conn, key));
        }
        let status = match Picture::kept(conn, key) {
            Some(picture) if picture.merged || picture.closed => return None,
            Some(_) => "open",
            None => "",
        };
        Some(json!({"key": PrKey::shown_of(key), "status": status, "url": ""}))
    }

    pub fn all(conn: &Connection) -> Vec<(String, String)> {
        Keep::on(conn)
            .notes(KIND)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(name, key)| Some((name.rsplit_once('/')?.0.to_string(), key)))
            .collect()
    }

    pub fn add(conn: &mut Connection, pr: &str, key: &str) -> Result<(), Failure> {
        Keep::on(conn).note_put(KIND, &format!("{pr}/{key}"), key)
    }

    pub fn forget_everywhere(conn: &mut Connection, key: &str) -> Result<(), Failure> {
        for (pr, _) in Self::all(conn).into_iter().filter(|(_, one)| one == key) {
            Keep::on(conn).note_del(KIND, &format!("{pr}/{key}"))?;
        }
        Ok(())
    }

    pub fn clear(conn: &mut Connection, pr: &str) -> Result<(), Failure> {
        Keep::on(conn).note_del_under(KIND, &Self::under(pr))
    }
}

#[cfg(test)]
#[path = "tests/mergeafter.rs"]
mod tests;
