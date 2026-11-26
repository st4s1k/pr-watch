use super::files::{object, put_beside, say, who};
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::gaterule::MODES;
use serde_json::{Map, Value};
use std::path::Path;

pub const USAGE: &str = "usage: gate-set <json object>";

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
        let path = DevHome::of(tools).join("state/gate.json");
        let mut gate = object(&path);
        let was = gate.clone();
        gate.extend(change);
        put_beside(&path, &Value::Object(gate.clone()).to_string())?;
        if gate.get("mode") != was.get("mode") || gate.get("rate_now") != was.get("rate_now") {
            let _ = std::fs::remove_file(DevHome::of(tools).join("state/gate-pieces.json"));
        }
        Self::tell(tools, board, &was, &gate);
        Ok(String::new())
    }

    fn shown(gate: &Map<String, Value>, key: &str) -> String {
        match gate.get(key) {
            Some(Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
            None => "unset".into(),
        }
    }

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
