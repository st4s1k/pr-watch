//! The plan adapter: your Claude plan's use, as `/usage` shows it. Claude Code's own login is read from the system's
//! secret store (the Keychain item "Claude Code-credentials" on macOS, Credential Manager on Windows, Secret Service on
//! Linux; Claude Code's `.credentials.json` where it keeps the login in a file) and the address Claude Code itself
//! calls is asked over HTTPS. The address is not published: a changed answer is a failed read, never a crash. The token
//! stays in a local of `read`: never written, never refreshed. `PRW_PLAN_ADDRESS` (with `PRW_PLAN_TOKEN`) is the
//! stand-in for tests (`PRW_PLAN_TYPE` for the plan type); with it the secret store is never touched.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::time::{Duration, Instant};

use reqwest::blocking::Client;
use serde_json::Value;

use crate::home;

const ENTRY: &str = "Claude Code-credentials";
const ADDRESS: &str = "https://api.anthropic.com/api/oauth/usage";
/// The whole read (the secret store, then the address) may take this long; past it the read has failed.
/// What the usage address sees of us: it refuses a read with no User-Agent with 429 sooner. Claude Code's own form.
const USER_AGENT: &str = "claude-code/2.1.0";
const LIMIT: Duration = Duration::from_secs(10);
/// The test stand-in for the limit, in milliseconds.
const LIMIT_STAND_IN: &str = "PRW_PLAN_LIMIT_MS";
/// The test stand-in for the login's `subscriptionType`.
const TYPE_STAND_IN: &str = "PRW_PLAN_TYPE";

/// The plan's periods: % used, and the reset of each (a window with none is not running). A plan with no 5-hour limit
/// (Ultra) has no `window`. `kind` is the plan type Claude Code's login names ("max"), when it names one.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub week: f64,
    pub week_reset: String,
    pub window: Option<f64>,
    pub window_reset: Option<String>,
    pub kind: Option<String>,
}

/// The plan now; the error says why not in a few words ("not logged in to Claude Code", "HTTP 401", "the answer
/// changed", "no network").
pub fn read() -> Result<Plan, String> {
    let started = Instant::now();
    let limit = limit();
    let (address, token, kind) = match std::env::var("PRW_PLAN_ADDRESS") {
        Ok(address) => (
            address,
            std::env::var("PRW_PLAN_TOKEN").unwrap_or_default(),
            std::env::var(TYPE_STAND_IN)
                .ok()
                .filter(|kind| !kind.is_empty()),
        ),
        Err(_) => {
            let (token, kind) = login(limit)?;
            (ADDRESS.to_string(), token, kind)
        }
    };
    let client = Client::builder()
        .timeout(
            limit
                .saturating_sub(started.elapsed())
                .max(Duration::from_millis(1)),
        )
        .build()
        .map_err(|_| "no network".to_string())?;
    let answer = client
        .get(address)
        .bearer_auth(token)
        .header("anthropic-beta", "oauth-2025-04-20")
        .header("User-Agent", USER_AGENT)
        .send()
        .map_err(|_| "no network".to_string())?;
    if !answer.status().is_success() {
        return Err(format!("HTTP {}", answer.status().as_u16()));
    }
    let body: Value = answer.json().map_err(|_| "no network".to_string())?;
    parse(&body, kind).ok_or_else(|| "the answer changed".into())
}

fn limit() -> Duration {
    std::env::var(LIMIT_STAND_IN)
        .ok()
        .and_then(|ms| ms.parse().ok())
        .map_or(LIMIT, Duration::from_millis)
}

/// The plan in the usage address's answer; None when it is not the shape it was (a week has a reset). A period the
/// answer lacks, or gives as null, is a limit the plan does not have.
pub fn parse(body: &Value, kind: Option<String>) -> Option<Plan> {
    let week = body.get("seven_day")?;
    let window = body.get("five_hour").filter(|window| !window.is_null());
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
        window: match window {
            Some(window) => Some(used(window)?),
            None => None,
        },
        window_reset: window.and_then(reset),
        kind,
    })
}

/// Claude Code's access token and plan type: the secret store's item (a JSON text with `claudeAiOauth.accessToken` and
/// `.subscriptionType`, or the token itself), else Claude Code's file.
fn login(limit: Duration) -> Result<(String, Option<String>), String> {
    let stored = secret_store_item(limit).or_else(credentials_file);
    let stored = stored.as_deref();
    stored
        .and_then(token_in)
        .map(|token| (token, stored.and_then(kind_in)))
        .ok_or_else(|| "not logged in to Claude Code".into())
}

/// macOS: Apple's own `security` command reads the item, as Claude Code does, so the Keychain asks for no password
/// (prw is ad-hoc signed: read by prw itself, every update would be a new app to ask). The secret stays in the
/// returned text. `PRW_SECURITY_COMMAND` is the stand-in for the command's path in tests.
#[cfg(target_os = "macos")]
fn secret_store_item(limit: Duration) -> Option<String> {
    let command =
        std::env::var("PRW_SECURITY_COMMAND").unwrap_or_else(|_| "/usr/bin/security".into());
    security_item(&command, limit)
}

#[cfg(target_os = "macos")]
fn security_item(command: &str, limit: Duration) -> Option<String> {
    use std::io::Read;
    let mut child = std::process::Command::new(command)
        .args(["find-generic-password", "-s", ENTRY, "-w"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < limit => std::thread::sleep(Duration::from_millis(20)),
            // past the limit (a keychain waiting for an answer): the command is ended
            _ => {
                child.kill().ok();
                child.wait().ok();
                return None;
            }
        }
    };
    let mut text = String::new();
    child.stdout.take()?.read_to_string(&mut text).ok()?;
    status.success().then_some(text)
}

/// Windows and Linux: the secret store through the keyring crate.
#[cfg(not(target_os = "macos"))]
fn secret_store_item(_limit: Duration) -> Option<String> {
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default();
    keyring::Entry::new(ENTRY, &user)
        .and_then(|entry| entry.get_password())
        .ok()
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

/// The plan type in the login's JSON text ("ultra" for max 20x: its `subscriptionType` and the multiplier of its
/// `rateLimitTier`), None for a bare token or a login that names none.
fn kind_in(raw: &str) -> Option<String> {
    word(&serde_json::from_str::<Value>(raw.trim()).ok()?["claudeAiOauth"])
}

/// The subscription type, then the tier's multiplier when it has one ("pro" and "default_claude_pro_2x" give "pro 2x"); a
/// max plan reads by Anthropic's names since 2026-10-30: 20x is "ultra", 5x is "max"
fn word(oauth: &Value) -> Option<String> {
    let kind = oauth["subscriptionType"]
        .as_str()
        .filter(|kind| !kind.is_empty())?;
    let times = oauth["rateLimitTier"]
        .as_str()
        .and_then(|tier| tier.rsplit('_').next())
        .filter(|last| {
            last.strip_suffix('x')
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        });
    Some(match (kind, times) {
        ("max", Some("20x")) => "ultra".to_string(),
        ("max", Some("5x")) => "max".to_string(),
        (_, Some(x)) => format!("{kind} {x}"),
        (_, None) => kind.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn week() -> Value {
        json!({"utilization": 99, "resets_at": "2026-11-09T07:00:00+00:00"})
    }

    #[test]
    fn a_period_the_answer_lacks_is_a_limit_the_plan_does_not_have() {
        let named = |body: &Value| parse(body, Some("ultra".into())).unwrap();
        let missing = named(&json!({"seven_day": week()}));
        assert_eq!((missing.window, missing.window_reset), (None, None));
        assert_eq!(missing.kind.as_deref(), Some("ultra"));
        let null = named(&json!({"five_hour": null, "seven_day": week()}));
        assert_eq!(null.window, None);
        let idle = named(
            &json!({"five_hour": {"utilization": null, "resets_at": null}, "seven_day": week()}),
        );
        assert_eq!((idle.window, idle.window_reset), (Some(0.0), None));
        assert_eq!(parse(&json!({"five_hour": null}), None), None);
    }

    #[cfg(target_os = "macos")]
    fn stand_in(dir: &std::path::Path, body: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("security");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.to_str().unwrap().to_string()
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn on_macos_the_login_is_read_through_the_security_command() {
        let dir = std::env::temp_dir().join(format!("prw-security-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ok = stand_in(
            &dir,
            r#"[ "$*" = "find-generic-password -s Claude Code-credentials -w" ] && echo '{"claudeAiOauth": {"accessToken": "t1", "subscriptionType": "max"}}'"#,
        );
        let raw = security_item(&ok, Duration::from_secs(60)).unwrap();
        assert_eq!(token_in(&raw).as_deref(), Some("t1"));
        assert_eq!(kind_in(&raw).as_deref(), Some("max"));
        let failing = stand_in(&dir, "exit 44");
        assert_eq!(security_item(&failing, Duration::from_secs(60)), None);
        assert_eq!(
            security_item("/nonexistent/security", Duration::from_secs(60)),
            None
        );
        let waiting = stand_in(&dir, "sleep 30");
        let at = Instant::now();
        assert_eq!(security_item(&waiting, Duration::from_millis(300)), None);
        assert!(at.elapsed() < Duration::from_secs(20), "ended at its limit");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_plan_type_is_the_logins_subscription_type() {
        let login = r#"{"claudeAiOauth": {"accessToken": "t", "subscriptionType": "max"}}"#;
        assert_eq!(kind_in(login).as_deref(), Some("max"));
        assert_eq!(kind_in("a-bare-token"), None);
        assert_eq!(kind_in(r#"{"claudeAiOauth": {"accessToken": "t"}}"#), None);
        let tiered = |tier: &str| {
            kind_in(&format!(
                r#"{{"claudeAiOauth": {{"subscriptionType": "max", "rateLimitTier": "{tier}"}}}}"#
            ))
        };
        assert_eq!(tiered("default_claude_max_20x").as_deref(), Some("ultra"));
        assert_eq!(tiered("default_claude_max_5x").as_deref(), Some("max"));
        assert_eq!(tiered("default_claude_max").as_deref(), Some("max"));
        assert_eq!(tiered("").as_deref(), Some("max"));
    }
}
