//! What the updates remember, one JSON object in pr-watch.db: the last look (`checkedAt`, `error`, the releases it
//! read), the automatic update's tries (`autoTried`, `autoRetry`, `autoResult`, `autoWait`, `notified`) and the mark
//! of an update that installs (`installing`).

use prw_core::statedir::StateDir;
use prw_core::{keep, store};
use serde_json::{json, Map, Value};

const KEY: &str = "update";

/// The state folder's saved updates.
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
            let _ = keep::Keep::on(&conn).serve_put(KEY, &saved.to_string());
        }
    }

    /// These fields changed, the rest as it was.
    pub(crate) fn remember(&self, fields: Value) {
        let mut saved = self.read();
        if let (Some(into), Value::Object(fields)) = (saved.as_object_mut(), fields) {
            into.extend(fields);
        }
        self.write(&saved);
    }

    /// The saved state without `key`.
    pub(crate) fn forget(&self, key: &str) {
        let mut saved = self.read();
        if let Some(map) = saved.as_object_mut() {
            Map::remove(map, key);
        }
        self.write(&saved);
    }
}
