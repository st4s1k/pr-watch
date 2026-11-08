// Anthropic's usage numbers as /usage shows them, with Claude Code's own login (twin of usage/usageworld.mjs fetchRaw
// and the macOS path of crates/core/src/plan.rs; `kind()` is the plan's type, as crates/core/src/plan.rs reads it). The login is read with /usr/bin/security, not the keyring crate: on macOS
// each rebuilt program would make the Keychain ask, a window on the maintainer's screen. The address is the one Claude
// Code itself uses, not a published API: it may change with a Claude Code update.
use serde_json::Value;
use std::process::Command;
use std::time::Duration;

const ADDRESS: &str = "https://api.anthropic.com/api/oauth/usage";
const TIMEOUT: Duration = Duration::from_secs(15);

/// Claude Code's login as `security` prints it: a bare token, or json with `claudeAiOauth`; none with no login
fn login() -> Result<Option<String>, String> {
    let out = Command::new("/usr/bin/security").args(["find-generic-password", "-s", "Claude Code-credentials", "-w"]).output().map_err(|e| e.to_string())?;
    let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok((!raw.is_empty()).then_some(raw))
}

/// The login's json, when it is json (a bare token is not)
fn oauth(raw: &str) -> Option<Value> {
    raw.starts_with('{').then(|| serde_json::from_str::<Value>(raw).ok()).flatten()
}

/// The token of Claude Code's login: a bare token, or the json's `claudeAiOauth.accessToken`; none with no login
fn token() -> Result<Option<String>, String> {
    let Some(raw) = login()? else { return Ok(None) };
    let token = match oauth(&raw) {
        Some(json) => json["claudeAiOauth"]["accessToken"].as_str().unwrap_or("").to_string(),
        None if raw.starts_with('{') => return Err("the login is not json".into()),
        None => raw,
    };
    Ok((!token.is_empty()).then_some(token))
}

/// The plan's type as the login names it: its `subscriptionType` ("max", "ultra", "pro") and the multiplier of its
/// `rateLimitTier`, as "max 20x"; none when it does not say
pub fn kind() -> Option<String> {
    word(&oauth(&login().ok()??)?["claudeAiOauth"])
}

/// The subscription type, then the tier's multiplier when it has one: "max" and "default_claude_max_20x" give "max 20x"
fn word(oauth: &Value) -> Option<String> {
    let kind = oauth["subscriptionType"].as_str().filter(|kind| !kind.is_empty())?;
    let times = oauth["rateLimitTier"].as_str().and_then(|tier| tier.rsplit('_').next()).filter(|last| {
        last.strip_suffix('x').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    });
    Some(times.map_or(kind.to_string(), |x| format!("{kind} {x}")))
}

/// The numbers as Anthropic gives them ({five_hour: {utilization, resets_at}, seven_day: {...}}); null with no login; an
/// error when the login or the address does not answer
pub fn fetch() -> Result<Value, String> {
    let Some(token) = token()? else { return Ok(Value::Null) };
    let client = reqwest::blocking::Client::builder().timeout(TIMEOUT).build().map_err(|e| e.to_string())?;
    let answer = client.get(ADDRESS).bearer_auth(token).header("anthropic-beta", "oauth-2025-04-20").send().map_err(|e| e.to_string())?;
    if !answer.status().is_success() {
        return Err(format!("HTTP {}", answer.status().as_u16()));
    }
    answer.json().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_plan_word_takes_the_tiers_multiplier() {
        let of = |oauth: Value| word(&oauth).unwrap();
        assert_eq!(of(json!({"subscriptionType": "max", "rateLimitTier": "default_claude_max_20x"})), "max 20x");
        assert_eq!(of(json!({"subscriptionType": "max"})), "max");
        assert_eq!(of(json!({"subscriptionType": "max", "rateLimitTier": "default_claude_max"})), "max");
        assert_eq!(of(json!({"subscriptionType": "max", "rateLimitTier": ""})), "max");
        assert_eq!(word(&json!({"rateLimitTier": "default_claude_max_20x"})), None);
    }
}
