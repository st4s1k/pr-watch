use prw_store::keep::Keep;
use prw_store::store::Connection;
use prw_types::failure::Failure;
use serde_json::Value;

use crate::mergeafterread::MergeAfterRead;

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
            .map(|(_, key)| MergeAfterRead::shown(conn, &key))
            .collect()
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
