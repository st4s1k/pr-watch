use prw_store::keep;
use prw_store::store::Connection;
use prw_types::failure::Failure;
use serde_json::Value;

pub(crate) struct Note<'a> {
    pub(crate) kind: &'a str,
    pub(crate) key: &'a str,
}

impl Note<'_> {
    pub(crate) fn get(&self, conn: &Connection) -> Result<Value, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(self.kind, self.key)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null))
    }

    pub(crate) fn put(&self, conn: &mut Connection, value: &Value) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(self.kind, self.key, &value.to_string())
    }

    pub(crate) fn del(&self, conn: &mut Connection) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(self.kind, self.key)
    }
}
