//! What the updates remember, one JSON object in pr-watch.db: the last look (`checkedAt`, `error`, the releases it
//! read), the automatic update's tries (`autoTried`, `autoRetry`, `autoResult`, `autoWait`, `notified`) and the mark
//! of an update that installs (`installing`).

use prw_core::statedir::StateDir;
use prw_core::{keep, store};
use serde_json::{json, Map, Value};

const KEY: &str = "update";

pub fn read(state_dir: &StateDir) -> Value {
    store::open(&state_dir.db())
        .ok()
        .and_then(|conn| keep::serve_get(&conn, KEY).ok().flatten())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({}))
}

pub fn write(state_dir: &StateDir, saved: &Value) {
    if let Ok(mut conn) = store::open(&state_dir.db()) {
        let _ = keep::serve_put(&mut conn, KEY, &saved.to_string());
    }
}

/// These fields changed, the rest as it was.
pub fn remember(state_dir: &StateDir, fields: Value) {
    let mut saved = read(state_dir);
    if let (Some(into), Value::Object(fields)) = (saved.as_object_mut(), fields) {
        into.extend(fields);
    }
    write(state_dir, &saved);
}

/// The saved state without `key`.
pub fn forget(state_dir: &StateDir, key: &str) {
    let mut saved = read(state_dir);
    if let Some(map) = saved.as_object_mut() {
        Map::remove(map, key);
    }
    write(state_dir, &saved);
}
