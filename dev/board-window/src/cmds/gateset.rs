// `gate-set <json>`: state/gate.json (what the builds may use, the usage gate) written whole: its fields now, the JSON's
// fields over them (the devboard's "Builds may use" picker gives {"mode": "auto"}). Written to a file beside it, then
// moved over, so the gate never reads half a file. Twin of runner/ts/tools/gate-set.mjs.
use super::files::{object, put_beside};
use crate::reader::gaterule::MODES;
use serde_json::Value;
use std::path::Path;

pub const USAGE: &str = "usage: gate-set <json object>";

pub fn run(tools: &Path, args: &[String]) -> Result<String, String> {
    let Some(Value::Object(change)) = args.first().and_then(|a| serde_json::from_str(a).ok()) else {
        return Err(USAGE.into());
    };
    if let Some(mode) = change.get("mode") {
        if !MODES.iter().any(|m| mode.as_str() == Some(m.key())) {
            let keys: Vec<&str> = MODES.iter().map(|m| m.key()).collect();
            return Err(format!("mode is one of {}", keys.join(", ")));
        }
    }
    let path = tools.join("state/gate.json");
    let mut gate = object(&path);
    gate.extend(change);
    put_beside(&path, &Value::Object(gate).to_string())?;
    Ok(String::new())
}
