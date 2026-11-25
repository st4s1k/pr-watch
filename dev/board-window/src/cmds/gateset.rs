// `gate-set <json>`: state/gate.json (what the builds may use, the usage gate) written whole: its fields now, the JSON's
// fields over them (the devboard's "Builds may use" picker gives {"mode": "auto"}). Written to a file beside it, then
// moved over, so the gate never reads half a file. A change leaves a line in queue.log (who, mode and keep).
use super::files::{object, put_beside, say, who};
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::gaterule::MODES;
use serde_json::{Map, Value};
use std::path::Path;

pub const USAGE: &str = "usage: gate-set <json object>";

/// The gate setting, as one type
pub struct GateSet;

impl GateSet {
    pub fn run(tools: &Path, args: &[String], board: bool) -> Result<String, Error> {
        let Some(Value::Object(change)) = args.first().and_then(|a| serde_json::from_str(a).ok())
        else {
            return Err(Error::Usage(USAGE.into()));
        };
        if let Some(mode) = change.get("mode") {
            if !MODES.iter().any(|m| mode.as_str() == Some(m.key())) {
                let keys: Vec<&str> = MODES.iter().map(|m| m.key()).collect();
                return Err(Error::Refused(format!(
                    "mode is one of {}",
                    keys.join(", ")
                )));
            }
        }
        let path = DevHome::of(&tools).join("state/gate.json");
        let mut gate = object(&path);
        let was = gate.clone();
        gate.extend(change);
        put_beside(&path, &Value::Object(gate.clone()).to_string())?;
        if gate.get("mode") != was.get("mode") || gate.get("rate_now") != was.get("rate_now") {
            // A switch (or the rate's "from now") starts the line afresh: the next look makes the first piece (the maintainer, 2026-11-10: count from the switch)
            let _ = std::fs::remove_file(DevHome::of(&tools).join("state/gate-pieces.json"));
        }
        Self::tell(tools, board, &was, &gate);
        Ok(String::new())
    }

    /// A field as queue.log has it: its text or number, "unset" when the file had none
    fn shown(gate: &Map<String, Value>, key: &str) -> String {
        match gate.get(key) {
            Some(Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
            None => "unset".into(),
        }
    }

    /// queue.log: mode and keep always, then each other field that changed, and who changed the gate; nothing if none did
    fn tell(tools: &Path, board: bool, was: &Map<String, Value>, now: &Map<String, Value>) {
        if was == now {
            return;
        }
        let mut keys: Vec<&str> = vec!["mode", "keep"];
        let more: Vec<&str> = now
            .keys()
            .map(String::as_str)
            .filter(|k| !keys.contains(k) && Self::shown(was, k) != Self::shown(now, k))
            .collect();
        keys.extend(more);
        let parts: Vec<String> = keys
            .iter()
            .map(|k| format!("{k} {} → {}", Self::shown(was, k), Self::shown(now, k)))
            .collect();
        say(
            tools,
            &format!("setting: usage gate: {}, {}", parts.join(", "), who(board)),
        );
    }
}
