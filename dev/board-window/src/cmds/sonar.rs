// `prw-dev run sonar-up`: makes sure the local SonarQube (http://localhost:9000) is up before a scan. Exit 0: up. Exit 3: it
// cannot be, and the one line it prints says why (Docker not running, no SonarQube container, the start failed, not up in
// 3 min). A stopped `sonarqube` container (a Docker restart does that) is started and waited for, the maintainer
// 2026-10-27: "not the stopped container, it's easily startable"; then it prints "sonar: started its stopped container" on
// stderr, after it removes the leftover mcp/sonarqube containers (they ate the Docker VM memory and OOM-killed the server);
// a server that never comes up after an OOM kill says "Docker memory". SONAR_WAIT and SONAR_POLL (seconds) are for the tests. `sonar-rescan` is sonarscan.rs.
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::Error;

/// What `up` asks of Docker and the server (a made-up world in the tests)
pub trait Up {
    fn docker_up(&self) -> bool;
    fn status_up(&self) -> bool; // the server's status page says UP
    fn running(&self) -> Option<bool>; // the sonarqube container runs; none when there is none
    fn start(&self) -> bool;
    fn clear_mcp(&self); // removes the leftover mcp/sonarqube containers: they eat the Docker VM memory
    fn killed(&self) -> bool; // the sonarqube container was killed for lack of memory
    fn sleep(&self, secs: u64);
}

/// Waits until the server is up: true when it started the stopped container, false when it was up or running already; the
/// Err is the one line why it cannot be
pub fn up(w: &dyn Up, wait: u64, poll: u64) -> Result<bool, Error> {
    if !w.docker_up() {
        return Err(Error::Failed("Docker not running".into())); // first: the server runs in it
    }
    if w.status_up() {
        return Ok(false);
    }
    let running = w.running().ok_or_else(|| Error::Failed("no SonarQube container".into()))?;
    if !running {
        w.clear_mcp(); // before the start, so Elasticsearch has room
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
        w.sleep(poll); // running but not UP yet (just started, or still starting): wait
        waited += poll;
    }
    if w.killed() {
        return Err(Error::Failed("Docker memory: SonarQube was killed for lack of memory".into()));
    }
    Err(Error::Failed(format!("SonarQube not up after {} min", wait / 60)))
}

/// Docker and the server for real
pub struct Real;

impl Real {
    fn docker(args: &[&str]) -> Option<String> {
        let out = Command::new("docker").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
}

impl Up for Real {
    fn docker_up(&self) -> bool {
        Self::docker(&["info"]).is_some()
    }
    fn status_up(&self) -> bool {
        let client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(5)).build();
        let body = client.and_then(|c| c.get("http://localhost:9000/api/system/status").send()).and_then(|r| r.error_for_status()).and_then(|r| r.text());
        body.is_ok_and(|b| b.contains("\"UP\""))
    }
    fn running(&self) -> Option<bool> {
        Self::docker(&["inspect", "-f", "{{.State.Running}}", "sonarqube"]).map(|s| s == "true")
    }
    fn start(&self) -> bool {
        Self::docker(&["start", "sonarqube"]).is_some()
    }
    fn clear_mcp(&self) {
        let ids = Self::docker(&["ps", "-aq", "--filter", "ancestor=mcp/sonarqube"]).unwrap_or_default(); // never the sonarqube server
        for id in ids.split_whitespace() {
            Self::docker(&["rm", "-f", id]);
        }
    }
    fn killed(&self) -> bool {
        Self::docker(&["inspect", "-f", "{{.State.OOMKilled}}", "sonarqube"]).is_some_and(|s| s == "true")
    }
    fn sleep(&self, secs: u64) {
        std::thread::sleep(Duration::from_secs(secs));
    }
}

/// `up` for real, SONAR_WAIT (180) and SONAR_POLL (5) seconds
pub fn up_now() -> Result<bool, Error> {
    let seconds = |name: &str, default: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default);
    up(&Real, seconds("SONAR_WAIT", 180), seconds("SONAR_POLL", 5))
}

/// `sonar-up` and `sonar-rescan`, which exit 3 when the server cannot be up (`run` cannot): the exit status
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
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// docker and the server as made up: the server comes up `after` waits once the container runs (None: never)
    struct Made {
        docker: bool,
        oom: bool,
        container: Option<bool>,
        starts: bool,
        up_at_start: bool,
        after: Option<u32>,
        started: Cell<bool>,
        waits: Cell<u32>,
        calls: RefCell<Vec<&'static str>>,
    }

    fn made() -> Made {
        Made { docker: true, oom: false, container: Some(false), starts: true, up_at_start: false, after: Some(0), started: Cell::new(false), waits: Cell::new(0), calls: RefCell::new(vec![]) }
    }

    impl Up for Made {
        fn docker_up(&self) -> bool {
            self.docker
        }
        fn status_up(&self) -> bool {
            self.up_at_start || ((self.container == Some(true) || self.started.get()) && self.after.is_some_and(|a| self.waits.get() >= a))
        }
        fn running(&self) -> Option<bool> {
            self.container
        }
        fn start(&self) -> bool {
            self.calls.borrow_mut().push("start");
            self.started.set(self.starts);
            self.starts
        }
        fn clear_mcp(&self) {
            self.calls.borrow_mut().push("clear");
        }
        fn killed(&self) -> bool {
            self.oom
        }
        fn sleep(&self, _: u64) {
            self.waits.set(self.waits.get() + 1);
        }
    }

    #[test]
    fn a_stopped_container_is_started_and_waited_for() {
        let w = Made { after: Some(1), ..made() };
        assert!(up(&w, 2, 1).unwrap());
        assert_eq!(*w.calls.borrow(), ["clear", "start"]); // the leftovers go first
        assert_eq!(w.waits.get(), 1);
    }

    #[test]
    fn a_killed_container_that_never_comes_up_says_docker_memory() {
        let w = Made { after: None, oom: true, ..made() };
        assert_eq!(up(&w, 2, 1).unwrap_err().to_string(), "Docker memory: SonarQube was killed for lack of memory");
    }

    #[test]
    fn a_server_already_up_gets_no_start() {
        let w = Made { up_at_start: true, ..made() };
        assert!(!up(&w, 2, 1).unwrap());
        assert!(w.calls.borrow().is_empty());
    }

    #[test]
    fn a_running_container_that_is_not_up_yet_is_waited_for_not_started() {
        let w = Made { container: Some(true), after: Some(1), ..made() };
        assert!(!up(&w, 2, 1).unwrap());
        assert!(w.calls.borrow().is_empty());
    }

    #[test]
    fn no_container_a_failed_start_docker_down_and_never_up_each_say_their_line() {
        assert_eq!(up(&Made { container: None, ..made() }, 2, 1).unwrap_err().to_string(), "no SonarQube container");
        assert_eq!(up(&Made { starts: false, ..made() }, 2, 1).unwrap_err().to_string(), "SonarQube container did not start");
        assert_eq!(up(&Made { docker: false, ..made() }, 2, 1).unwrap_err().to_string(), "Docker not running");
        assert_eq!(up(&Made { after: None, ..made() }, 180, 60).unwrap_err().to_string(), "SonarQube not up after 3 min");
    }
}
