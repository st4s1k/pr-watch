//! GET /api/config: what Settings draws as it opens: config.json as written (null while it does not read: Settings says
//! why, with Undo last save), the state folder, every key's default, the rules Save applies, and what config.json breaks
//! of them, marked red at once.

use prw_core::machine;
use prw_core::statedir::StateDir;
use serde_json::{json, Value};

use crate::check::validate;
use crate::file::{broken, moved, read_raw};
use crate::{defaults, fields, permissions, rows};

pub fn answer(state_dir: &StateDir) -> Value {
    let (broke, raw) = (broken(state_dir), read_raw(state_dir).ok().flatten());
    let file = state_dir.config();
    let errors = raw
        .as_ref()
        .map_or_else(|| json!({}), |raw| Value::Object(validate(raw, false).0));
    json!({
        "config": raw.as_ref().map(moved), "broken": broke, "path": file,
        "home": machine::user_dir().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default(),
        "stateDir": state_dir, "hasBackup": file.with_extension("json.bak").exists(),
        "defaults": defaults::page(), "rules": fields::page(), "rowRules": rows::page(),
        "permissionRules": permissions::rules(), "errors": errors,
    })
}
