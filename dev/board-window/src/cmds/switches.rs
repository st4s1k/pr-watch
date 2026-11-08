// The two switches of the devboard's Settings: `api-credit on|off` (the flag state/api-key.on and the dollar count in
// state/api-credit.json) and `antigravity on|off` (the flag state/antigravity.on and the end of a refusal wait). Twins of
// setSwitch in runner/ts/apicredit.mjs and setAntigravity in antigravity.mjs, which the runners still use.
use super::files::{object, pretty, put_beside};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

/// Whether the call says on (true) or off (false); anything else is no call
fn on_off(args: &[String]) -> Option<bool> {
    match args.first().map(String::as_str) {
        Some("on") => Some(true),
        Some("off") => Some(false),
        _ => None,
    }
}

/// The API credit switch: on puts the flag and starts the count from now (the dollars spent stay, "used up" goes)
pub fn api_credit(tools: &Path, args: &[String]) -> Result<String, String> {
    let on = on_off(args).ok_or("usage: api-credit on|off")?;
    let state = tools.join("state");
    let flag = state.join("api-key.on");
    if !on {
        let _ = fs::remove_file(&flag);
        return Ok(String::new());
    }
    let old = object(&state.join("api-credit.json"));
    let spent = old.get("spent").and_then(Value::as_f64).filter(|n| n.is_finite() && *n >= 0.0).unwrap_or(0.0);
    let sessions: Vec<Value> = old.get("sessions").and_then(Value::as_array).into_iter().flatten()
        .filter_map(|e| Some(json!({"at": e.get("at")?.as_str()?, "usd": e.get("usd")?.as_f64().filter(|u| *u >= 0.0)?})))
        .collect();
    let since = jiff::Timestamp::now().strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
    let credit = json!({"since": since, "spent": spent, "sessions": sessions});
    put_beside(&state.join("api-credit.json"), &(pretty(&credit) + "\n"))?;
    fs::write(&flag, "x").map_err(|e| e.to_string())?;
    Ok(String::new())
}

/// The Antigravity master switch: on puts the flag and ends the waits (a press means try now), off takes the flag away
pub fn antigravity(tools: &Path, args: &[String]) -> Result<String, String> {
    let on = on_off(args).ok_or("usage: antigravity on|off")?;
    let state = tools.join("state");
    if !on {
        let _ = fs::remove_file(state.join("antigravity.on"));
        return Ok(String::new());
    }
    fs::write(state.join("antigravity.on"), "x").map_err(|e| e.to_string())?;
    for wait in ["antigravity-until", "antigravity-misses", "antigravity-gemini-until", "antigravity-gemini-misses", "antigravity-flash-until", "antigravity-flash-misses"] {
        let _ = fs::remove_file(state.join(wait));
    }
    Ok(String::new())
}
