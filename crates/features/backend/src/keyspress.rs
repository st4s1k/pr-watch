use prw_core::keymap::KeyMap;
use prw_store::memory::Memory;
use prw_store::store::Store;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::runtime::AppRuntime;

pub struct KeyRoutes;

impl KeyRoutes {
    pub fn read(state_dir: &StateDir) -> (u16, Value) {
        let kept = Store::open_read(&state_dir.db())
            .map_err(|why| why.to_string())
            .and_then(|conn| Memory::on(&conn).kept_keys().map_err(|why| why.line));
        match kept {
            Ok(keys) => (200, json!({"keys": keys.to_value()})),
            Err(why) => (500, json!({"ok": false, "message": why})),
        }
    }

    pub fn keep(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let keys = match KeyMap::parse(&request["keys"]) {
            Ok(keys) => keys,
            Err(rule) => return (400, json!({"ok": false, "message": rule.to_string()})),
        };
        match runtime.write_blocking(move |conn| Memory::on(conn).keep_keys(&keys, clock::now())) {
            Ok(Ok(())) => (200, json!({"ok": true, "message": "Kept."})),
            Ok(Err(why)) => (500, json!({"ok": false, "message": why.line})),
            Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
        }
    }
}
