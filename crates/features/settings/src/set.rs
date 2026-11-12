//! One key of config.json changed by a press or a word: read as it is, the key set, saved whole at once, and the change
//! in the settings log with who pressed. No backup (a switch is not a Save of the form).
use prw_core::statedir::StateDir;

use serde_json::{json, Value};

use crate::file::{broken, read_raw};
use crate::save::save;

/// Who a word or a press is, in the settings log: `PR_WATCH_BY`, else the word itself.
pub fn by(word: &str) -> String {
    std::env::var("PR_WATCH_BY")
        .ok()
        .filter(|by| !by.is_empty())
        .unwrap_or_else(|| format!("prw {word}"))
}

/// config.json as it is, for a change: an error says why it cannot be changed (it does not read).
pub fn open(state_dir: &StateDir) -> Result<Value, String> {
    if let Some(why) = broken(state_dir) {
        return Err(why);
    }
    Ok(read_raw(state_dir)?.unwrap_or_else(|| json!({})))
}

/// The dotted `path` set in `raw` (a dict made on the way where there is none).
pub fn put(raw: &mut Value, path: &[&str], value: Value) {
    let mut at = raw;
    for name in path {
        if !at.is_object() {
            *at = json!({});
        }
        at = &mut at[*name];
    }
    *at = value;
}

/// Save `path` = `value`, as `who`.
pub fn key(state_dir: &StateDir, path: &[&str], value: Value, who: &str) -> Result<(), String> {
    let mut raw = open(state_dir)?;
    put(&mut raw, path, value);
    save(state_dir, &raw, false, who)
}
