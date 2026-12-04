use super::files::{object, pretty, put_beside};
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::agy;
use crate::session::agy::KEY_FLAG;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;

pub struct Switches;

impl Switches {
    fn on_off(args: &[String]) -> Option<bool> {
        match args.first().map(String::as_str) {
            Some("on") => Some(true),
            Some("off") => Some(false),
            _ => None,
        }
    }

    pub fn api_credit(tools: &Path, args: &[String]) -> Result<String, Error> {
        let on =
            Self::on_off(args).ok_or_else(|| Error::Usage("usage: api-credit on|off".into()))?;
        let state = DevHome::of(tools).join("state");
        let flag = state.join("api-key.on");
        if !on {
            let _ = fs::remove_file(&flag);
            return Ok(String::new());
        }
        let (spent, sessions, _) = Self::old_credit(&state);
        let credit = json!({"since": Self::stamp(jiff::Timestamp::now()), "spent": spent, "sessions": sessions});
        put_beside(&state.join("api-credit.json"), &(pretty(&credit) + "\n"))?;
        fs::write(&flag, "x")?;
        Ok(String::new())
    }

    fn stamp(at: jiff::Timestamp) -> String {
        at.strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
    }

    fn old_credit(state: &Path) -> (f64, Vec<Value>, Map<String, Value>) {
        let old = object(&state.join("api-credit.json"));
        let spent = old
            .get("spent")
            .and_then(Value::as_f64)
            .filter(|n| n.is_finite() && *n >= 0.0)
            .unwrap_or(0.0);
        let sessions: Vec<Value> = old.get("sessions").and_then(Value::as_array).into_iter().flatten()
            .filter_map(|e| Some(json!({"at": e.get("at")?.as_str()?, "usd": e.get("usd")?.as_f64().filter(|u| *u >= 0.0)?})))
            .collect();
        let words = ["since", "used_up_at"]
            .iter()
            .filter_map(|k| {
                Some((
                    k.to_string(),
                    Value::String(old.get(*k)?.as_str().filter(|s| !s.is_empty())?.to_string()),
                ))
            })
            .collect();
        (spent, sessions, words)
    }

    pub fn spend(state: &Path, usd: f64, now: jiff::Timestamp) {
        if !state.join("api-key.on").exists() {
            return;
        }
        let usd = if usd.is_finite() && usd >= 0.0 {
            usd
        } else {
            0.0
        };
        let (spent, mut sessions, words) = Self::old_credit(state);
        sessions.push(json!({"at": Self::stamp(now), "usd": usd}));
        let oldest = now - jiff::SignedDuration::from_hours(8 * 24);
        sessions.retain(|e| {
            e["at"]
                .as_str()
                .and_then(|a| a.parse::<jiff::Timestamp>().ok())
                .is_some_and(|at| at >= oldest)
        });
        let mut credit = json!({"since": words.get("since").cloned().unwrap_or(json!("")), "spent": ((spent + usd) * 1e6).round() / 1e6, "sessions": sessions});
        if let Some(used) = words
            .get("used_up_at")
            .filter(|_| usd == 0.0 || Self::credit_rests(state, now))
        {
            credit["used_up_at"] = used.clone();
        }
        let _ = put_beside(&state.join("api-credit.json"), &(pretty(&credit) + "\n"));
    }

    pub fn used_up(state: &Path, now: jiff::Timestamp) -> bool {
        if !state.join("api-key.on").exists() {
            return false;
        }
        let (spent, sessions, words) = Self::old_credit(state);
        let credit = json!({"since": words.get("since").cloned().unwrap_or(json!("")), "spent": spent, "sessions": sessions, "used_up_at": Self::stamp(now)});
        let _ = put_beside(&state.join("api-credit.json"), &(pretty(&credit) + "\n"));
        !words.contains_key("used_up_at")
    }

    pub fn credit_rests(state: &Path, now: jiff::Timestamp) -> bool {
        let used = Self::old_credit(state)
            .2
            .get("used_up_at")
            .and_then(Value::as_str)
            .and_then(|t| t.parse::<jiff::Timestamp>().ok());
        used.is_some_and(|at| now < at + jiff::SignedDuration::from_hours(1))
    }

    pub fn antigravity(tools: &Path, args: &[String]) -> Result<String, Error> {
        let state = DevHome::of(tools).join("state");
        let way = args.first().map(String::as_str);
        if let Some(way @ ("key" | "signin")) = way {
            let flag = state.join(KEY_FLAG);
            if way == "key" {
                fs::write(flag, "x")?;
            } else {
                let _ = fs::remove_file(flag);
            }
            agy::mark_stale(&state);
            return Ok(String::new());
        }
        let on = Self::on_off(args)
            .ok_or_else(|| Error::Usage("usage: antigravity on|off|key|signin".into()))?;
        if !on {
            let _ = fs::remove_file(state.join("antigravity.on"));
            return Ok(String::new());
        }
        let _ = fs::remove_file(state.join("antigravity-off.json"));
        fs::write(state.join("antigravity.on"), "x")?;
        Ok(String::new())
    }

    pub fn off_for_sign_in(state: &Path, now: jiff::Timestamp) {
        let _ = fs::remove_file(state.join("antigravity.on"));
        let _ = put_beside(
            &state.join("antigravity-off.json"),
            &(pretty(&json!({"at": Self::stamp(now)})) + "\n"),
        );
    }
}
