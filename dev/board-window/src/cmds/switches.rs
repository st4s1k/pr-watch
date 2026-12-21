use super::files::{object, pretty, put_unique};
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::sources::{Step, Way};
use crate::session::masters::Masters;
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

    pub fn source(tools: &Path, args: &[String]) -> Result<String, Error> {
        let usage = || Error::Usage("usage: source-switch <source word> on|off".into());
        let step = args
            .first()
            .and_then(|word| {
                Step::ALL
                    .into_iter()
                    .find(|step| step.word() == word.as_str())
            })
            .ok_or_else(usage)?;
        let on = Self::on_off(&args[1..]).ok_or_else(usage)?;
        let state = DevHome::of(tools).join("state");
        if let Some(why) = Masters::read(&state).1 {
            return Err(Error::Unread(why));
        }
        if on && step == Step::Api {
            let (spent, sessions, _) = Self::old_credit(&state);
            let credit = json!({"since": Self::stamp(jiff::Timestamp::now()), "spent": spent, "sessions": sessions});
            put_unique(&state.join("api-credit.json"), &(pretty(&credit) + "\n"))?;
        }
        if on && matches!(step, Step::Agy(_, Way::Api)) {
            let _ = fs::remove_file(state.join("antigravity-off.json"));
        }
        Masters::set(&state, step, on)?;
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
        if !Masters::of(state).is_on(Step::Api) {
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
        let _ = put_unique(&state.join("api-credit.json"), &(pretty(&credit) + "\n"));
    }

    pub fn used_up(state: &Path, now: jiff::Timestamp) -> bool {
        if !Masters::of(state).is_on(Step::Api) {
            return false;
        }
        let (spent, sessions, words) = Self::old_credit(state);
        let credit = json!({"since": words.get("since").cloned().unwrap_or(json!("")), "spent": spent, "sessions": sessions, "used_up_at": Self::stamp(now)});
        let _ = put_unique(&state.join("api-credit.json"), &(pretty(&credit) + "\n"));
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

    pub fn off_for_sign_in(state: &Path, step: Step, now: jiff::Timestamp) {
        let _ = Masters::set(state, step, false);
        let _ = put_unique(
            &state.join("antigravity-off.json"),
            &(pretty(&json!({"at": Self::stamp(now)})) + "\n"),
        );
    }
}
