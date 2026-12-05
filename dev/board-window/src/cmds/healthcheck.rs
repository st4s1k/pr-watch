use crate::cmds::devhome::DevHome;
use crate::slow;
use num_traits::ToPrimitive;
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
const TIME: &str = "%Y-%m-%dT%H:%M:%S";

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
        failing: failing
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
        red_since,
    }
}

pub fn fresh(h: &Map<String, Value>, now_ms: i64, seconds: f64, tz: &jiff::tz::TimeZone) -> bool {
    let at = h
        .get("at")
        .and_then(Value::as_str)
        .filter(|a| !a.is_empty());
    let then = at
        .and_then(|a| a.parse::<jiff::civil::DateTime>().ok())
        .and_then(|d| d.to_zoned(tz.clone()).ok());
    then.is_some_and(|t| {
        (now_ms - t.timestamp().as_millisecond())
            .to_f64()
            .unwrap_or_default()
            / 1000.0
            < seconds
    })
}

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
    words.iter().map(std::string::ToString::to_string).collect()
}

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

fn claude_servers() -> bool {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build();
    client.is_ok_and(|c| c.get("https://api.anthropic.com/").send().is_ok())
}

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

fn load(file: &Path) -> Map<String, Value> {
    super::files::object(file)
}

fn check(tools: &Path, file: &Path) -> Health {
    let repo = std::env::var_os("PR_WATCH_REPO").map_or_else(
        || tools.parent().unwrap_or(tools).to_path_buf(),
        PathBuf::from,
    );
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
    let _ = std::fs::create_dir_all(DevHome::of(tools).join("state"));
    slow::keep(
        tools,
        "health.json",
        &serde_json::to_string(&h).unwrap_or_default(),
    );
    h
}

pub fn look(tools: &Path, cached: Option<f64>) -> Health {
    let file = DevHome::of(tools).join("state/health.json");
    let kept = cached.and_then(|seconds| {
        let old = load(&file);
        let now = jiff::Timestamp::now().as_millisecond();
        fresh(&old, now, seconds, &jiff::tz::TimeZone::system())
            .then(|| serde_json::from_value::<Health>(Value::Object(old)).ok())
            .flatten()
    });
    kept.unwrap_or_else(|| check(tools, &file))
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let cached = match args {
        [flag, n] if flag == "--cached" => Some(n.parse::<f64>().unwrap_or(f64::NAN)),
        _ => None,
    };
    let h = look(tools, cached);
    println!("{}", health_line(&h));
    i32::from(!h.green)
}
