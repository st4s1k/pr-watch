//! What the usage feature keeps in pr-watch.db (as notes): a value is JSON text under a kind and a key.
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use serde_json::Value;

pub fn get(conn: &Connection, kind: &str, key: &str) -> Result<Value, Failure> {
    Ok(keep::note_get(conn, kind, key)?
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null))
}

pub fn put(conn: &mut Connection, kind: &str, key: &str, value: &Value) -> Result<(), Failure> {
    keep::note_put(conn, kind, key, &value.to_string())
}

pub fn del(conn: &mut Connection, kind: &str, key: &str) -> Result<(), Failure> {
    keep::note_del(conn, kind, key)
}
