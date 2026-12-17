use prw_core::log::OrLog;
use prw_store::{keep, store};
use prw_types::statedir::StateDir;
use serde_json::{json, Map, Value};

const KEY: &str = "update";

pub(crate) struct Saved<'a>(pub &'a StateDir);

impl Saved<'_> {
    pub(crate) fn read(&self) -> Value {
        store::open(&self.0.db())
            .ok()
            .and_then(|conn| keep::Keep::on(&conn).serve_get(KEY).ok().flatten())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}))
    }

    pub(crate) fn write(&self, saved: &Value) {
        if let Ok(conn) = store::open(&self.0.db()) {
            keep::Keep::on(&conn)
                .serve_put(KEY, &saved.to_string())
                .or_log("update status");
        }
    }

    pub(crate) fn remember(&self, fields: Value) {
        let mut saved = self.read();
        if let (Some(into), Value::Object(fields)) = (saved.as_object_mut(), fields) {
            into.extend(fields);
        }
        self.write(&saved);
    }

    pub(crate) fn forget(&self, key: &str) {
        let mut saved = self.read();
        if let Some(map) = saved.as_object_mut() {
            Map::remove(map, key);
        }
        self.write(&saved);
    }
}
