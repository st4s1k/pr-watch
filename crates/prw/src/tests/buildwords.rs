#![allow(clippy::disallowed_methods)] // the test starts its own outside programs
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::*;

/// A foreign build: adopted by launchd once the outer `sh` ends, so it is outside this test's tree. Killed on drop.
struct Foreign(u32);

impl Foreign {
    fn start() -> Self {
        let script =
            format!("sh -c 'while :; do sleep 1; done' {LAUNCHER} >/dev/null 2>&1 & echo $!");
        let out = Command::new("sh").args(["-c", &script]).output().unwrap();
        let pid = String::from_utf8_lossy(&out.stdout).trim().parse().unwrap();
        let one = Self(pid);
        // Under load the shell may not have run its `sh -c` yet: wait until the list shows the build.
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

/// The process list cut to one pid, so another runner's build on this Mac never decides a test.
fn only(pid: u32) -> Result<Vec<Running>, Failure> {
    BuildWait::running().map(|all| all.into_iter().filter(|one| one.pid == pid).collect())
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
        let _ = tx.send(small(50, 10_000).wait(|| {
            let found = only(pid);
            if matches!(&found, Ok(list) if !list.is_empty()) {
                let _ = seen_tx.send(());
            }
            found
        }));
    });
    // under load the first `ps` can take longer than 300 ms: end the build only once the wait has seen it
    seen_rx
        .recv_timeout(Duration::from_secs(20))
        .expect("the wait sees the build");
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
    child.end();
    let said = rx.recv_timeout(Duration::from_secs(20)).unwrap().unwrap();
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
    let pids: Vec<u32> = small(50, 300)
        .others(BuildWait::running().unwrap())
        .iter()
        .map(|one| one.pid)
        .collect();
    assert!(pids.contains(&child.0));
    assert!(!pids.contains(&own.0.id()));
    assert_eq!(
        small(50, 300).wait(|| Ok(vec![])).unwrap(),
        "no other build\n"
    );
}

/// A child of the test, killed on drop.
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
