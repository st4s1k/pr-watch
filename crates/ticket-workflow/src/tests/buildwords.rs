#![allow(clippy::disallowed_methods)]
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::*;

struct Foreign(u32);

impl Foreign {
    fn start() -> Self {
        let script =
            format!("sh -c 'while :; do sleep 1; done' {LAUNCHER} >/dev/null 2>&1 & echo $!");
        let out = Command::new("sh").args(["-c", &script]).output().unwrap();
        let pid = String::from_utf8_lossy(&out.stdout).trim().parse().unwrap();
        let one = Self(pid);
        let until = Instant::now() + Duration::from_secs(20);
        while only(pid).map_or(true, |seen| seen.is_empty()) && Instant::now() < until {
            thread::sleep(Duration::from_millis(20));
        }
        one
    }

    fn end(&self) {
        let _ = Command::new("kill").arg(self.0.to_string()).status();
    }
}

const ANOTHER_HOST: u32 = u32::MAX;

fn another_host() -> Running {
    Running {
        pid: ANOTHER_HOST,
        ppid: 1,
        command: HOST.into(),
    }
}

fn under_another_host(all: Vec<Running>, pid: u32) -> Vec<Running> {
    let found: Vec<Running> = all
        .into_iter()
        .filter(|one| one.pid == pid)
        .map(|one| Running {
            ppid: ANOTHER_HOST,
            ..one
        })
        .collect();
    if found.is_empty() {
        found
    } else {
        found.into_iter().chain([another_host()]).collect()
    }
}

fn only(pid: u32) -> Result<Vec<Running>, Failure> {
    Processes::list(&prw_adapters::programs::HostPrograms).map(|all| under_another_host(all.0, pid))
}

impl Drop for Foreign {
    fn drop(&mut self) {
        self.end();
    }
}

fn small(poll: u64, cap: u64) -> BuildWait {
    BuildWait {
        poll: Duration::from_millis(poll),
        cap: Duration::from_millis(cap),
    }
}

#[test]
fn build_wait_holds_until_a_foreign_build_ends() {
    let child = Foreign::start();
    let pid = child.0;
    let (tx, rx) = mpsc::channel();
    let (seen_tx, seen_rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(small(50, 120_000).wait(|| {
            let found = only(pid);
            if matches!(&found, Ok(list) if !list.is_empty()) {
                let _ = seen_tx.send(());
            }
            found
        }));
    });
    seen_rx
        .recv_timeout(Duration::from_secs(90))
        .expect("the wait sees the build");
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
    child.end();
    let said = rx.recv_timeout(Duration::from_secs(90)).unwrap().unwrap();
    assert!(said.starts_with("waited "), "{said}");
    assert!(said.contains(&format!("pid {pid}")), "{said}");
}

#[test]
fn build_wait_gives_up_at_its_cap() {
    let child = Foreign::start();
    let began = Instant::now();
    let failure = small(50, 300).wait(|| only(child.0)).unwrap_err();
    assert_eq!(failure.code, 1);
    assert!(failure.line.contains("gave up"), "{}", failure.line);
    assert!(
        failure.line.contains(&format!("pid {}", child.0)),
        "{}",
        failure.line
    );
    let took = began.elapsed();
    assert!(took >= Duration::from_millis(300) && took < Duration::from_secs(5));
}

#[test]
fn build_wait_skips_its_own_tree() {
    let child = Foreign::start();
    let own = Command::new("sh")
        .args(["-c", "while :; do sleep 1; done", LAUNCHER])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let own = Own(own);
    let mut seen: Vec<Running> = Processes::list(&prw_adapters::programs::HostPrograms)
        .unwrap()
        .0
        .into_iter()
        .map(|one| {
            if one.pid == child.0 {
                Running {
                    ppid: ANOTHER_HOST,
                    ..one
                }
            } else {
                one
            }
        })
        .collect();
    seen.push(another_host());
    let pids: Vec<u32> = BuildWait::others(seen).iter().map(|one| one.pid).collect();
    assert!(pids.contains(&child.0));
    assert!(!pids.contains(&own.0.id()));
    assert_eq!(
        small(50, 300).wait(|| Ok(vec![])).unwrap(),
        "no other build\n"
    );
}

struct Own(std::process::Child);

impl Drop for Own {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

#[test]
fn build_wait_sees_a_build_script_run_by_its_interpreter() {
    for command in [
        "/bin/sh ./gradlew test",
        "/bin/bash ./gradlew build",
        "/bin/sh /usr/bin/gradle test",
        "/Library/Frameworks/Python.framework/Versions/3.12/Resources/Python.app/Contents/MacOS/Python -m pytest",
    ] {
        assert!(BuildWait::is_build(command), "{command}");
    }
    for command in ["/bin/sh ./notes.sh", "/bin/sh -c ls", "/bin/zsh"] {
        assert!(!BuildWait::is_build(command), "{command}");
    }
}

#[test]
fn build_wait_ignores_a_shell_that_only_looks_for_builds() {
    let look = format!("/bin/zsh -c -l eval 'pgrep -fl {LAUNCHER} | head'");
    assert!(!BuildWait::is_build(&look), "{look}");
    let grep = format!("sh -c ps -ax | grep {LAUNCHER}");
    assert!(!BuildWait::is_build(&grep), "{grep}");
}

#[test]
fn build_wait_sees_a_running_nextest() {
    assert!(BuildWait::is_build(
        "/Users/x/.cargo/bin/cargo-nextest nextest run -p prw"
    ));
    assert!(!BuildWait::is_build(
        "/Users/x/.cargo/bin/cargo-nextest nextest list"
    ));
}

const HOST: &str = "/Users/x/bin/pr-watch-session --state-dir /s/a/state -- claude";

fn at(pid: u32, ppid: u32, command: &str) -> Running {
    Running {
        pid,
        ppid,
        command: command.into(),
    }
}

fn waited_on(all: Vec<Running>) -> Vec<u32> {
    BuildWait::others(all).iter().map(|one| one.pid).collect()
}

#[test]
fn build_wait_ignores_a_build_outside_any_job_session() {
    let own = std::process::id();
    let all = vec![
        at(100, 1, HOST),
        at(101, 100, "claude"),
        at(own, 101, "prw wait-build"),
        at(200, 1, "claude"),
        at(
            201,
            200,
            "/Users/x/.cargo/bin/cargo-nextest nextest run -p prw",
        ),
        at(300, 1, "/bin/zsh"),
        at(301, 300, &format!("java {LAUNCHER}")),
    ];
    assert_eq!(waited_on(all), Vec::<u32>::new());
}

#[test]
fn build_wait_sees_a_build_of_another_job_session() {
    let own = std::process::id();
    let all = vec![
        at(100, 1, HOST),
        at(101, 100, "claude"),
        at(own, 101, "prw wait-build"),
        at(400, 1, HOST),
        at(401, 400, "claude"),
        at(402, 401, "/bin/zsh"),
        at(403, 402, &format!("java {LAUNCHER}")),
    ];
    assert_eq!(waited_on(all), vec![403]);
}

#[test]
fn build_wait_ignores_the_build_of_its_own_job_session() {
    let own = std::process::id();
    let all = vec![
        at(100, 1, HOST),
        at(101, 100, "claude"),
        at(own, 101, "prw wait-build"),
        at(102, 101, &format!("java {LAUNCHER}")),
    ];
    assert_eq!(waited_on(all), Vec::<u32>::new());
}
