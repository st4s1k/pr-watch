use prw_store::keep::{Keep, MERGES_AFTER_PR};
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

use crate::mergeafterread::MergeAfterRead;
use crate::picture::Picture;

pub struct MergeAfter;

impl MergeAfter {
    fn under(pr: &str) -> String {
        format!("{pr}/")
    }

    pub fn of(conn: &Db, pr: &str) -> Vec<Value> {
        Keep::on(conn)
            .notes_under(MERGES_AFTER_PR, &Self::under(pr))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(_, key)| Self::shown(conn, &key))
            .collect()
    }

    fn shown(conn: &Db, key: &str) -> Option<Value> {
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

    pub fn all(conn: &Db) -> Vec<(String, String)> {
        Keep::on(conn)
            .notes(MERGES_AFTER_PR)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(name, key)| Some((name.rsplit_once('/')?.0.to_string(), key)))
            .collect()
    }

    pub fn add(conn: &mut Db, pr: &str, key: &str) -> Result<(), Failure> {
        Keep::on(conn).note_put(MERGES_AFTER_PR, &format!("{pr}/{key}"), key)
    }

    pub fn forget_everywhere(conn: &mut Db, key: &str) -> Result<(), Failure> {
        for (pr, _) in Self::all(conn).into_iter().filter(|(_, one)| one == key) {
            Keep::on(conn).note_del(MERGES_AFTER_PR, &format!("{pr}/{key}"))?;
        }
        Ok(())
    }

    pub fn clear(conn: &mut Db, pr: &str) -> Result<(), Failure> {
        Keep::on(conn).note_del_under(MERGES_AFTER_PR, &Self::under(pr))
    }
}

#[cfg(test)]
#[path = "tests/mergeafter.rs"]
mod tests;
