//! The plan adapter: your Claude plan's use, as `/usage` shows it. Claude Code's own login is read from the system's
//! secret store (the Keychain item "Claude Code-credentials" on macOS, Credential Manager on Windows, Secret Service on
//! Linux; Claude Code's `.credentials.json` where it keeps the login in a file) and the address Claude Code itself
//! calls is asked over HTTPS. The address is not published: a changed answer is a failed read, never a crash. The token
//! stays in a local of `read`: never written, never refreshed. `PRW_PLAN_ADDRESS` (with `PRW_PLAN_TOKEN`) is the
//! stand-in for tests; with it the secret store is never touched.
use std::time::Duration;

use reqwest::blocking::Client;
use serde_json::Value;

use crate::home;

const ENTRY: &str = "Claude Code-credentials";
const ADDRESS: &str = "https://api.anthropic.com/api/oauth/usage";
const TIMEOUT: Duration = Duration::from_secs(15);

/// The plan's two periods: % used, and the reset of each (a window with none is not running).
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub week: f64,
    pub week_reset: String,
    pub window: f64,
    pub window_reset: Option<String>,
}

/// The plan now; the error says why not in a few words ("not logged in to Claude Code", "HTTP 401", "the answer
/// changed", "no network").
pub fn read() -> Result<Plan, String> {
    let (address, token) = match std::env::var("PRW_PLAN_ADDRESS") {
        Ok(address) => (address, std::env::var("PRW_PLAN_TOKEN").unwrap_or_default()),
        Err(_) => (ADDRESS.to_string(), token()?),
    };
    let client = Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|_| "no network".to_string())?;
    let answer = client
        .get(address)
        .bearer_auth(token)
        .header("anthropic-beta", "oauth-2025-04-20")
        .send()
        .map_err(|_| "no network".to_string())?;
    if !answer.status().is_success() {
        return Err(format!("HTTP {}", answer.status().as_u16()));
    }
    let body: Value = answer.json().map_err(|_| "no network".to_string())?;
    parse(&body).ok_or_else(|| "the answer changed".into())
}

/// The plan in the usage address's answer; None when it is not the shape it was (a week has a reset).
pub fn parse(body: &Value) -> Option<Plan> {
    let (window, week) = (body.get("five_hour")?, body.get("seven_day")?);
    let reset = |period: &Value| {
        period["resets_at"]
            .as_str()
            .filter(|text| !text.is_empty())
            .map(String::from)
    };
    let used = |period: &Value| match &period["utilization"] {
        Value::Null => Some(0.0),
        number => number.as_f64(),
    };
    Some(Plan {
        week: used(week)?,
        week_reset: reset(week)?,
        window: used(window)?,
        window_reset: reset(window),
    })
}

/// Claude Code's access token: the secret store's item (a JSON text with `claudeAiOauth.accessToken`, or the token
/// itself), else Claude Code's file.
fn token() -> Result<String, String> {
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default();
    let stored = keyring::Entry::new(ENTRY, &user)
        .and_then(|entry| entry.get_password())
        .ok()
        .or_else(credentials_file);
    stored
        .as_deref()
        .and_then(token_in)
        .ok_or_else(|| "not logged in to Claude Code".into())
}

fn credentials_file() -> Option<String> {
    let dir = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| home::user_dir().map(|home| home.join(".claude")))?;
    std::fs::read_to_string(dir.join(".credentials.json")).ok()
}

fn token_in(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let found = if raw.starts_with('{') {
        serde_json::from_str::<Value>(raw).ok()?["claudeAiOauth"]["accessToken"]
            .as_str()
            .map(String::from)
    } else {
        Some(raw.to_string())
    };
    found.filter(|token| !token.is_empty())
}
