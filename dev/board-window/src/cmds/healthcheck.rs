// `prw-dev run health-check [--cached N]`: can the runners work? Green when all three answer: GitHub
// (gh logged in on pr-watch's host), Claude's servers, and Claude Code's login. The runners start no Claude session while it is
// red, and go on by themselves once it is green again (the maintainer, 2026-10-06: "if connection disappears assume it's
// paused", "when connection reappears resume", "resumed automatically if healthcheck is green").
//
//   health-check            check now, write state/health.json, print one line; exit 0 green, 1 red
//   health-check --cached N use health.json when it is younger than N s, else check now
//
// state/health.json: {"green", "at", "failing": [what did not answer], "red_since": when it went red (null while green)}.
// The health loop (prw-dev run health-loop, src/control/healthloop.rs) runs it every 30 s as a process of its own, which the watchdog finds.
use crate::cmds::devhome::DevHome;
use crate::slow;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Health {
    pub green: bool,
    pub at: String,
    #[serde(default)]
    pub failing: Vec<String>,
    #[serde(default)]
    pub red_since: Option<String>,
}

const CHECKS: [&str; 3] = ["GitHub", "Claude's servers", "Claude's login"];
const TIME: &str = "%Y-%m-%dT%H:%M:%S"; // local time, to the second

/// The GitHub host of the clone's origin (git@host:owner/repo, https://host/owner/repo); github.com when none
pub fn host_of(url: &str) -> String {
    let host = url.find('@').map_or(url, |i| &url[i + 1..]);
    let host = host.find("://").map_or(host, |i| &host[i + 3..]);
    let host = host
        .split(':')
        .next()
        .and_then(|h| h.split('/').next())
        .unwrap_or("");
    if host.is_empty() {
        "github.com".to_string()
    } else {
        host.to_string()
    }
}

/// The record after a check: what did not answer, and since when it is red (the old record's time, while it stays red)
pub fn next_health(failing: &[&str], old: &Map<String, Value>, now: &jiff::Zoned) -> Health {
    let at = now.strftime(TIME).to_string();
    let red_since = if failing.is_empty() {
        None
    } else {
        Some(
            old.get("red_since")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map_or(at.clone(), str::to_string),
        )
    };
    Health {
        green: failing.is_empty(),
        at,
        failing: failing.iter().map(|f| f.to_string()).collect(),
        red_since,
    }
}

/// health.json younger than `seconds` (its `at`: local time, to the second); `now_ms` is the time now in epoch milliseconds
pub fn fresh(h: &Map<String, Value>, now_ms: i64, seconds: f64, tz: &jiff::tz::TimeZone) -> bool {
    let at = h
        .get("at")
        .and_then(Value::as_str)
        .filter(|a| !a.is_empty());
    let then = at
        .and_then(|a| a.parse::<jiff::civil::DateTime>().ok())
        .and_then(|d| d.to_zoned(tz.clone()).ok());
    then.is_some_and(|t| (now_ms - t.timestamp().as_millisecond()) as f64 / 1000.0 < seconds)
}

/// The one line it prints
pub fn health_line(h: &Health) -> String {
    if h.green {
        return "green".to_string();
    }
    format!(
        "red: {} not answering since {}",
        h.failing.join(", "),
        h.red_since
            .as_deref()
            .and_then(|s| s.get(11..16))
            .unwrap_or("")
    )
}

fn call(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

/// GitHub answers: gh is logged in on the host of the clone's origin
fn github(repo: &Path) -> bool {
    let url = slow::ran(
        &call(&[
            "git",
            "-C",
            &repo.display().to_string(),
            "remote",
            "get-url",
            "origin",
        ]),
        repo,
        Duration::from_secs(5),
    )
    .unwrap_or_default();
    let who = slow::ran(
        &call(&[
            "gh",
            "api",
            "user",
            "--hostname",
            &host_of(url.trim()),
            "--jq",
            ".login",
        ]),
        repo,
        Duration::from_secs(20),
    );
    who.is_ok_and(|w| !w.trim().is_empty())
}

/// Claude's servers answer: any answer is one (a 404 too)
fn claude_servers() -> bool {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build();
    client.is_ok_and(|c| c.get("https://api.anthropic.com/").send().is_ok())
}

/// Claude Code is logged in (slow at times: a slow answer is not "logged out")
fn claude_login(repo: &Path) -> bool {
    let said = slow::ran(
        &call(&["claude", "auth", "status"]),
        repo,
        Duration::from_secs(40),
    );
    said.ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_some_and(|v| v["loggedIn"] == Value::Bool(true))
}

/// The record the file holds; an empty one when none is there
fn load(file: &Path) -> Map<String, Value> {
    super::files::object(file)
}

/// The three checks at once, then state/health.json written whole
fn check(tools: &Path, file: &Path) -> Health {
    let repo = std::env::var_os("PR_WATCH_REPO")
        .map(PathBuf::from)
        .unwrap_or_else(|| tools.parent().unwrap_or(tools).to_path_buf());
    let answers = std::thread::scope(|s| {
        let (g, c, l) = (
            s.spawn(|| github(&repo)),
            s.spawn(claude_servers),
            s.spawn(|| claude_login(&repo)),
        );
        [
            g.join().unwrap_or(false),
            c.join().unwrap_or(false),
            l.join().unwrap_or(false),
        ]
    });
    let failing: Vec<&str> = CHECKS
        .iter()
        .zip(answers)
        .filter(|(_, ok)| !ok)
        .map(|(name, _)| *name)
        .collect();
    let h = next_health(&failing, &load(file), &jiff::Zoned::now());
    let _ = std::fs::create_dir_all(DevHome::of(&tools).join("state"));
    slow::keep(
        tools,
        "health.json",
        &serde_json::to_string(&h).unwrap_or_default(),
    ); // the health loop and a runner's own check may write at once
    h
}

/// The health now: the record of state/health.json while it is younger than `cached` seconds, else the three checks
pub fn look(tools: &Path, cached: Option<f64>) -> Health {
    let file = DevHome::of(&tools).join("state/health.json");
    let kept = cached.and_then(|seconds| {
        let old = load(&file);
        let now = jiff::Timestamp::now().as_millisecond();
        fresh(&old, now, seconds, &jiff::tz::TimeZone::system())
            .then(|| serde_json::from_value::<Health>(Value::Object(old)).ok())
            .flatten()
    });
    kept.unwrap_or_else(|| check(tools, &file))
}

/// `health-check [--cached N]`: one line; exit 0 green, 1 red
pub fn main(tools: &Path, args: &[String]) -> i32 {
    let cached = match args {
        [flag, n] if flag == "--cached" => Some(n.parse::<f64>().unwrap_or(f64::NAN)),
        _ => None,
    };
    let h = look(tools, cached);
    println!("{}", health_line(&h));
    if h.green {
        0
    } else {
        1
    }
}
