use crate::cmds::devhome::DevHome;
use crate::slow;
use num_traits::ToPrimitive;
use prw_core::cli::loginstatus::LoginStatus;
use prw_core::cli::Cli;
use prw_types::statedir::StateDir;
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

pub struct ProviderHealth {
    pub name: &'static str,
    pub installed: bool,
    pub network_ok: bool,
    pub logged_in: bool,
}

const TIME: &str = "%Y-%m-%dT%H:%M:%S";
const LOGINS: &str = "health-logins.json";
const GREEN_LOGIN_SECONDS: i64 = 600;

pub fn green_login(
    kept: Option<i64>,
    now: i64,
    probe: impl FnOnce() -> LoginStatus,
) -> Option<i64> {
    if let Some(at) = kept.filter(|at| (0..GREEN_LOGIN_SECONDS).contains(&(now - at))) {
        return Some(at);
    }
    match probe() {
        LoginStatus::SignedIn(_, _) => Some(now),
        LoginStatus::SignedOut(_) => None,
        LoginStatus::NoAnswer(_) => kept,
    }
}

pub fn evaluate(github_ok: bool, providers: &[ProviderHealth]) -> Vec<String> {
    let mut failing = Vec::new();
    if !github_ok {
        failing.push("GitHub".to_string());
    }
    let installed: Vec<&ProviderHealth> = providers.iter().filter(|p| p.installed).collect();
    if installed.is_empty() {
        failing.push("no provider".to_string());
        return failing;
    }
    if !installed.iter().any(|p| p.network_ok && p.logged_in) {
        for provider in installed {
            if !provider.network_ok {
                failing.push(format!("{}'s servers", provider.name));
            }
            if !provider.logged_in {
                failing.push(format!("{}'s login", provider.name));
            }
        }
    }
    failing
}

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
    crate::github::Github::new().signed_in(&host_of(url.trim()))
}

fn claude_servers() -> bool {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build();
    client.is_ok_and(|c| c.get("https://api.anthropic.com/").send().is_ok())
}

fn load(file: &Path) -> Map<String, Value> {
    super::files::object(file)
}

fn check(tools: &Path, file: &Path) -> Health {
    let repo = std::env::var_os("PR_WATCH_REPO").map_or_else(
        || tools.parent().unwrap_or(tools).to_path_buf(),
        PathBuf::from,
    );
    let state_dir = DevHome::of(tools).join("state");
    let _ = std::fs::create_dir_all(&state_dir);
    let logins = load(&state_dir.join(LOGINS));
    let now = jiff::Timestamp::now().as_second();
    let (github_ok, providers) = std::thread::scope(|s| {
        let g = s.spawn(|| github(&repo));
        let p: Vec<_> = Cli::ALL
            .into_iter()
            .map(|cli| {
                let state_dir = &state_dir;
                let logins = &logins;
                s.spawn(move || {
                    let name = if cli == Cli::Claude {
                        "Claude"
                    } else {
                        cli.name()
                    };
                    if cli.program().is_err() {
                        let absent = ProviderHealth {
                            name,
                            installed: false,
                            network_ok: true,
                            logged_in: true,
                        };
                        return (absent, None);
                    }
                    let provider = cli.provider();
                    let (network_ok, green_at) = std::thread::scope(|inner| {
                        let net = inner
                            .spawn(|| !provider.info().needs_network_probe() || claude_servers());
                        let login = inner.spawn(|| {
                            let kept = logins.get(name).and_then(Value::as_i64);
                            green_login(kept, now, || {
                                provider.login_status(&StateDir::new(state_dir.clone()))
                            })
                        });
                        (net.join().unwrap_or(false), login.join().ok().flatten())
                    });
                    let health = ProviderHealth {
                        name,
                        installed: true,
                        network_ok,
                        logged_in: green_at.is_some(),
                    };
                    (health, green_at)
                })
            })
            .collect();
        (
            g.join().unwrap_or(false),
            p.into_iter()
                .filter_map(|h| h.join().ok())
                .collect::<Vec<_>>(),
        )
    });
    let green: Map<String, Value> = providers
        .iter()
        .filter_map(|(provider, at)| at.map(|at| (provider.name.to_string(), at.into())))
        .collect();
    slow::keep(tools, LOGINS, &Value::Object(green).to_string());
    let providers: Vec<ProviderHealth> = providers.into_iter().map(|(health, _)| health).collect();
    let failing = evaluate(github_ok, &providers);
    let refs: Vec<&str> = failing.iter().map(String::as_str).collect();
    let h = next_health(&refs, &load(file), &jiff::Zoned::now());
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
