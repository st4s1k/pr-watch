use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::Error;

pub trait Up {
    fn docker_up(&self) -> bool;
    fn status_up(&self) -> bool;
    fn running(&self) -> Option<bool>;
    fn start(&self) -> bool;
    fn clear_mcp(&self);
    fn killed(&self) -> bool;
    fn sleep(&self, secs: u64);
}

pub fn up(w: &dyn Up, wait: u64, poll: u64) -> Result<bool, Error> {
    if !w.docker_up() {
        return Err(Error::Failed("Docker not running".into()));
    }
    if w.status_up() {
        return Ok(false);
    }
    let running = w
        .running()
        .ok_or_else(|| Error::Failed("no SonarQube container".into()))?;
    if !running {
        w.clear_mcp();
        if !w.start() {
            return Err(Error::Failed("SonarQube container did not start".into()));
        }
        eprintln!("sonar: started its stopped container");
    }
    let poll = poll.max(1);
    let mut waited = 0;
    while waited < wait {
        if w.status_up() {
            return Ok(!running);
        }
        w.sleep(poll);
        waited += poll;
    }
    if w.killed() {
        return Err(Error::Failed(
            "Docker memory: SonarQube was killed for lack of memory".into(),
        ));
    }
    Err(Error::Failed(format!(
        "SonarQube not up after {} min",
        wait / 60
    )))
}

pub struct Real;

impl Real {
    fn docker(args: &[&str]) -> Option<String> {
        let out = Command::new("docker")
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
}

impl Up for Real {
    fn docker_up(&self) -> bool {
        Self::docker(&["info"]).is_some()
    }
    fn status_up(&self) -> bool {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(5))
            .build();
        let body = client
            .and_then(|c| c.get("http://localhost:9000/api/system/status").send())
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.text());
        body.is_ok_and(|b| b.contains("\"UP\""))
    }
    fn running(&self) -> Option<bool> {
        Self::docker(&["inspect", "-f", "{{.State.Running}}", "sonarqube"]).map(|s| s == "true")
    }
    fn start(&self) -> bool {
        Self::docker(&["start", "sonarqube"]).is_some()
    }
    fn clear_mcp(&self) {
        let ids =
            Self::docker(&["ps", "-aq", "--filter", "ancestor=mcp/sonarqube"]).unwrap_or_default();
        for id in ids.split_whitespace() {
            Self::docker(&["rm", "-f", id]);
        }
    }
    fn killed(&self) -> bool {
        Self::docker(&["inspect", "-f", "{{.State.OOMKilled}}", "sonarqube"])
            .is_some_and(|s| s == "true")
    }
    fn sleep(&self, secs: u64) {
        std::thread::sleep(Duration::from_secs(secs));
    }
}

pub fn up_now() -> Result<bool, Error> {
    let seconds = |name: &str, default: u64| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    up(&Real, seconds("SONAR_WAIT", 180), seconds("SONAR_POLL", 5))
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    match args.split_first() {
        Some((name, rest)) if name == "sonar-up" && rest.is_empty() => match up_now() {
            Ok(_) => 0,
            Err(line) => {
                println!("{line}");
                3
            }
        },
        Some((name, rest)) if name == "sonar-rescan" => super::sonarscan::rescan(tools, rest),
        _ => {
            eprintln!("usage: sonar-up | sonar-rescan [--quiet] [--project <key>] [--dir <path>] [--only <a,b>]");
            2
        }
    }
}

#[cfg(test)]
#[path = "tests/sonar.rs"]
mod tests;
