#![allow(clippy::disallowed_methods)]
use std::time::{Duration, Instant};

use reqwest::blocking::Client;
use serde_json::Value;

use crate::clock;
use crate::computer::Computer;
use crate::PlanError;

const ENTRY: &str = "Claude Code-credentials";
const ADDRESS: &str = "https://api.anthropic.com/api/oauth/usage";
const USER_AGENT: &str = "claude-code/2.1.0";
const LIMIT: Duration = Duration::from_secs(10);
const LIMIT_STAND_IN: &str = "PRW_PLAN_LIMIT_MS";
const TYPE_STAND_IN: &str = "PRW_PLAN_TYPE";
pub const SHORTEST_WAIT: i64 = 300;
pub const LONGEST_WAIT: i64 = 7200;

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub week: f64,
    pub week_reset: String,
    pub window: Option<f64>,
    pub window_reset: Option<String>,
    pub kind: Option<String>,
}

pub(crate) fn read() -> Result<Plan, PlanError> {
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
        .map_err(|_| PlanError::NoNetwork)?;
    let answer = client
        .get(address)
        .bearer_auth(token)
        .header("anthropic-beta", "oauth-2025-04-20")
        .header("User-Agent", USER_AGENT)
        .send()
        .map_err(|_| PlanError::NoNetwork)?;
    if answer.status().as_u16() == 429 {
        let asked = answer
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| retry_after(value, clock::now()));
        return Err(PlanError::Limited {
            until: asked.map(|until| {
                until.clamp(clock::now() + SHORTEST_WAIT, clock::now() + LONGEST_WAIT)
            }),
        });
    }
    if !answer.status().is_success() {
        return Err(PlanError::Http(answer.status().as_u16()));
    }
    let text = answer.text().map_err(|_| PlanError::NoNetwork)?;
    let body: Value = serde_json::from_str(&text).map_err(|_| PlanError::AnswerChanged)?;
    parse(&body, kind).ok_or(PlanError::AnswerChanged)
}

fn retry_after(value: &str, now: i64) -> Option<i64> {
    let value = value.trim();
    value
        .parse::<i64>()
        .ok()
        .map(|seconds| now + seconds)
        .or_else(|| {
            chrono::DateTime::parse_from_rfc2822(value)
                .ok()
                .map(|date| date.timestamp())
        })
}

fn limit() -> Duration {
    std::env::var(LIMIT_STAND_IN)
        .ok()
        .and_then(|ms| ms.parse().ok())
        .map_or(LIMIT, Duration::from_millis)
}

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

fn login(limit: Duration) -> Result<(String, Option<String>), PlanError> {
    let stored = secret_store_item(limit).or_else(credentials_file);
    let stored = stored.as_deref();
    stored
        .and_then(token_in)
        .map(|token| (token, stored.and_then(kind_in)))
        .ok_or(PlanError::NotLoggedIn)
}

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
        .or_else(|| Computer::user_dir().map(|home| home.join(".claude")))?;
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

fn kind_in(raw: &str) -> Option<String> {
    word(&serde_json::from_str::<Value>(raw.trim()).ok()?["claudeAiOauth"])
}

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
#[path = "tests/plan.rs"]
mod tests;
