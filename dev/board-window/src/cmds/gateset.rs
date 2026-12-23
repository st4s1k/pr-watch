use super::files::{put_unique, say, strict_object, who};
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::gaterule::{MODES, SPEND_LANES, SPEND_UNTILS};
use serde_json::{Map, Value};
use std::path::Path;

pub const USAGE: &str = "usage: gate-set <json object>";

pub struct GateSet;

impl GateSet {
    fn validate(change: &Map<String, Value>) -> Result<(), Error> {
        if let Some(mode) = change.get("mode") {
            if !MODES.iter().any(|m| mode.as_str() == Some(m.key())) {
                let keys: Vec<&str> = MODES.iter().map(|m| m.key()).collect();
                return Err(Error::Refused(format!(
                    "mode is one of {}",
                    keys.join(", ")
                )));
            }
        }
        if change.get("follow_line").is_some_and(|v| !v.is_boolean()) {
            return Err(Error::Refused("follow_line is true or false".into()));
        }
        if let Some(v) = change.get("spend") {
            let ok = v
                .as_f64()
                .is_some_and(|n| !n.is_nan() && (0.0..=50.0).contains(&n));
            if !ok {
                return Err(Error::Refused("spend is a number from 0 to 50".into()));
            }
        }
        if let Some(v) = change.get("spend_until") {
            let ok = v.is_null()
                || v.as_str()
                    .is_some_and(|s| s.is_empty() || SPEND_UNTILS.contains(&s));
            if !ok {
                return Err(Error::Refused(format!(
                    "spend_until is one of {}",
                    SPEND_UNTILS.join(", ")
                )));
            }
        }
        for key in ["spend_at", "spend_end"] {
            if let Some(v) = change.get(key) {
                if !v.is_null() && v.as_i64().is_none() {
                    return Err(Error::Refused(format!("{key} is a timestamp in ms")));
                }
            }
        }
        Ok(())
    }

    pub fn run(tools: &Path, args: &[String], board: bool) -> Result<String, Error> {
        let Some(Value::Object(change)) = args.first().and_then(|a| serde_json::from_str(a).ok())
        else {
            return Err(Error::Usage(USAGE.into()));
        };
        Self::validate(&change)?;
        let path = DevHome::of(tools).join("state/gate.json");
        let mut gate = strict_object(&path, "state/gate.json")?;
        let was = gate.clone();
        let next_spend = change
            .get("spend")
            .and_then(Value::as_f64)
            .or_else(|| gate.get("spend").and_then(Value::as_f64))
            .unwrap_or(0.0);
        let touches_spend = change
            .get("spend")
            .and_then(Value::as_f64)
            .is_some_and(|n| n > 0.0)
            || (change.contains_key("spend_until") && next_spend > 0.0);
        let until = match change.get("spend_until") {
            Some(v) => v.as_str().filter(|s| !s.is_empty()),
            None => gate
                .get("spend_until")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty()),
        }
        .unwrap_or("tools");
        if touches_spend && SPEND_LANES.contains(&until) && crate::spend::lane_empty(tools, until) {
            return Err(Error::Refused(format!("The {until} lane is empty now.")));
        }
        if (touches_spend || (change.contains_key("spend_at") && next_spend > 0.0))
            && until == "time"
        {
            let next_at = match change.get("spend_at") {
                Some(v) => v.as_i64(),
                None => gate.get("spend_at").and_then(Value::as_i64),
            };
            if next_at.is_none() {
                return Err(Error::Refused(
                    "spend_at is needed when spend_until is time".into(),
                ));
            }
        }
        let clearing = change.get("spend").and_then(Value::as_f64) == Some(0.0);
        let replacing = change
            .get("spend")
            .and_then(Value::as_f64)
            .is_some_and(|n| n > 0.0)
            && !change.contains_key("spend_end");
        gate.extend(change);
        if clearing {
            gate.remove("spend_until");
            gate.remove("spend_at");
            gate.remove("spend_end");
        } else if replacing {
            gate.remove("spend_end");
        }
        put_unique(&path, &Value::Object(gate.clone()).to_string())?;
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
        let mut keys: Vec<&str> = vec!["mode"];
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
