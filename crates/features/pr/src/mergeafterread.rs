use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use serde_json::{json, Value};

const KIND: &str = "merge-after-read";

pub struct MergeAfterRead;

impl MergeAfterRead {
    pub fn of(conn: &Db, key: &str) -> Value {
        Keep::on(conn)
            .note_get(KIND, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null)
    }

    pub fn shown(conn: &Db, key: &str) -> Value {
        let read = Self::of(conn, key);
        let said = |field: &str| read[field].as_str().unwrap_or_default().to_string();
        json!({"key": key, "status": said("status"), "url": said("url")})
    }

    pub fn keys(conn: &Db) -> Vec<String> {
        Keep::on(conn)
            .notes(KIND)
            .unwrap_or_default()
            .into_iter()
            .map(|(key, _)| key)
            .collect()
    }

    pub fn put(conn: &mut Db, key: &str, read: &Value) -> Result<(), Failure> {
        if Self::of(conn, key) == *read {
            return Ok(());
        }
        Keep::on(conn).note_put(KIND, key, &read.to_string())
    }

    pub fn forget(conn: &mut Db, key: &str) -> Result<(), Failure> {
        Keep::on(conn).note_del(KIND, key)
    }
}
