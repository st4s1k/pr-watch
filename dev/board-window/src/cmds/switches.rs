// The two switches of the Sources card: `api-credit on|off` (the flag state/api-key.on and the dollar count in
// state/api-credit.json) and `antigravity on|off` (the flag state/antigravity.on). `used_up`: a session found the credit gone
// (session/world.rs); the switch stays on, the credit rests an hour (`credit_rests`) and a paid session ending after the rest clears it.
use super::files::{object, pretty, put_beside};
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;

/// The spend switches, as one type
pub struct Switches;

impl Switches {
    /// Whether the call says on (true) or off (false); anything else is no call
    fn on_off(args: &[String]) -> Option<bool> {
        match args.first().map(String::as_str) {
            Some("on") => Some(true),
            Some("off") => Some(false),
            _ => None,
        }
    }

    /// The API credit switch: on puts the flag and starts the count from now (the dollars spent stay, "used up" goes)
    pub fn api_credit(tools: &Path, args: &[String]) -> Result<String, Error> {
        let on =
            Self::on_off(args).ok_or_else(|| Error::Usage("usage: api-credit on|off".into()))?;
        let state = DevHome::of(&tools).join("state");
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

    /// A moment as the record writes it: 2026-10-24T17:00:00.000Z
    fn stamp(at: jiff::Timestamp) -> String {
        at.strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
    }

    /// The old record's dollars spent, its sessions that are well formed, and its `since` and `used_up_at` words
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

    /// A keyed session cost `usd` more at `now`: added while the switch is on (a cent kept: 0.1 + 0.2 shows as 0.3); a session
    /// more than 8 days older than `now` goes. It was `spend` in runner/ts/apicredit.mjs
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
            credit["used_up_at"] = used.clone(); // only a paid session ending after the rest says the credit is back
        }
        let _ = put_beside(&state.join("api-credit.json"), &(pretty(&credit) + "\n"));
    }

    /// The API credit ran out at `now`: the switch stays on, the record says when (the board's line) and the credit rests an hour
    /// (`credit_rests`). True for the first to find it (it says so), false when the switch is off or the record has a time already
    pub fn used_up(state: &Path, now: jiff::Timestamp) -> bool {
        if !state.join("api-key.on").exists() {
            return false;
        }
        let (spent, sessions, words) = Self::old_credit(state);
        let credit = json!({"since": words.get("since").cloned().unwrap_or(json!("")), "spent": spent, "sessions": sessions, "used_up_at": Self::stamp(now)});
        let _ = put_beside(&state.join("api-credit.json"), &(pretty(&credit) + "\n"));
        !words.contains_key("used_up_at")
    }

    /// The credit ran out less than an hour before `now`: it is skipped till then, then tried again
    pub fn credit_rests(state: &Path, now: jiff::Timestamp) -> bool {
        let used = Self::old_credit(state)
            .2
            .get("used_up_at")
            .and_then(Value::as_str)
            .and_then(|t| t.parse::<jiff::Timestamp>().ok());
        used.is_some_and(|at| now < at + jiff::SignedDuration::from_hours(1))
    }

    /// The Antigravity master switch: on puts the flag, off takes it away; the waits stay
    pub fn antigravity(tools: &Path, args: &[String]) -> Result<String, Error> {
        let on =
            Self::on_off(args).ok_or_else(|| Error::Usage("usage: antigravity on|off".into()))?;
        let state = DevHome::of(&tools).join("state");
        if !on {
            let _ = fs::remove_file(state.join("antigravity.on"));
            return Ok(String::new());
        }
        fs::write(state.join("antigravity.on"), "x")?;
        Ok(String::new())
    }
}
