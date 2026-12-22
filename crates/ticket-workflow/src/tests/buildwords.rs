#![allow(clippy::disallowed_methods)]
use std::cell::Cell;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use prw_core::macwait::Mark;
use std::path::PathBuf;

fn fresh_dir(stem: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("{stem}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

use super::*;

struct Build(Child);

impl Build {
    fn start() -> Self {
        let child = Command::new("sh")
            .args(["-c", "read line", LAUNCHER])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        Self(child)
    }

    fn pid(&self) -> u32 {
        self.0.id()
    }

    fn end(&mut self) {
        drop(self.0.stdin.take());
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

const ANOTHER_HOST: u32 = u32::MAX;

fn another_host(state_dir: &StateDir) -> Process {
    let folder = state_dir.display();
    at(
        ANOTHER_HOST,
        1,
        &format!("/Users/x/bin/pr-watch-session fix-2 --state-dir {folder} --job fix -- claude"),
    )
}

fn under_another_host(state_dir: &StateDir, all: Vec<Process>, pid: u32) -> Vec<Process> {
    let found: Vec<Process> = all
        .into_iter()
        .filter(|one| one.pid == pid)
        .map(|one| Process {
            ppid: ANOTHER_HOST,
            ..one
        })
        .collect();
    if found.is_empty() {
        found
    } else {
        found.into_iter().chain([another_host(state_dir)]).collect()
    }
}

fn only(state_dir: &StateDir, pid: u32) -> Result<Vec<Process>, Failure> {
    BuildWait::list(&prw_adapters::programs::HostPrograms)
        .map(|all| under_another_host(state_dir, all, pid))
}

fn marks(state_dir: &StateDir) -> Vec<Mark> {
    Macwait::new(state_dir).live()
}

fn a_wait_for(session: &str) -> Wait {
    Wait::Build {
        of: Some(session.into()),
        waiter: None,
    }
}

impl Drop for Build {
    fn drop(&mut self) {
        self.end();
    }
}

fn small(state_dir: &StateDir, poll: u64, cap: u64) -> BuildWait<'_> {
    BuildWait {
        state_dir,
        poll: Duration::from_millis(poll),
        cap: Duration::from_millis(cap),
    }
}

#[test]
fn build_wait_holds_until_a_foreign_build_ends() {
    let state_dir = StateDir::new(fresh_dir("prw-build-wait-holds"));
    let mut child = Build::start();
    let pid = child.pid();
    let (tx, rx) = mpsc::channel();
    let (seen_tx, seen_rx) = mpsc::channel();
    let waiting = state_dir.clone();
    thread::spawn(move || {
        let _ = tx.send(small(&waiting, 50, 120_000).wait(|| {
            let found = only(&waiting, pid);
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
    let state_dir = StateDir::new(fresh_dir("prw-build-wait-cap"));
    let child = Build::start();
    let began = Instant::now();
    let failure = small(&state_dir, 50, 300)
        .wait(|| only(&state_dir, child.pid()))
        .unwrap_err();
    assert_eq!(failure.code, 1);
    assert!(failure.line.contains("gave up"), "{}", failure.line);
    assert!(
        failure.line.contains(&format!("pid {}", child.pid())),
        "{}",
        failure.line
    );
    let took = began.elapsed();
    assert!(took >= Duration::from_millis(300) && took < Duration::from_secs(5));
    assert!(marks(&state_dir).is_empty());
}

#[test]
fn a_waiting_build_wait_has_a_mark_from_its_first_look_until_the_build_ends() {
    let state_dir = StateDir::new(fresh_dir("prw-build-wait-mark"));
    let build = format!("java {LAUNCHER}");
    let host = |pid: u32, name: &str| {
        let folder = state_dir.display();
        at(
            pid,
            1,
            &format!("/x/pr-watch-session {name} --state-dir {folder} --job fix -- claude"),
        )
    };
    let looks = Cell::new(0);
    let said = small(&state_dir, 1, 60_000).wait(|| {
        looks.set(looks.get() + 1);
        let shown: Vec<Wait> = marks(&state_dir).into_iter().map(|one| one.wait).collect();
        match looks.get() {
            1 => {
                assert_eq!(shown, []);
                Ok(vec![host(400, "fix-2"), at(401, 400, &build)])
            }
            2 => {
                assert_eq!(shown, [a_wait_for("fix-2")]);
                Ok(vec![host(500, "fix-3"), at(502, 500, &build)])
            }
            _ => {
                assert_eq!(shown, [a_wait_for("fix-3")]);
                Ok(vec![])
            }
        }
    });
    assert!(said.unwrap().contains("pid 502"));
    assert!(marks(&state_dir).is_empty());
}

#[test]
fn build_wait_skips_its_own_tree() {
    let state_dir = StateDir::new(fresh_dir("prw-build-wait-own"));
    let child = Build::start();
    let own = Build::start();
    let mut seen: Vec<Process> = BuildWait::list(&prw_adapters::programs::HostPrograms)
        .unwrap()
        .into_iter()
        .map(|one| {
            if one.pid == child.pid() {
                Process {
                    ppid: ANOTHER_HOST,
                    ..one
                }
            } else {
                one
            }
        })
        .collect();
    seen.push(another_host(&state_dir));
    let pids = waited_on_in(&state_dir, seen);
    assert!(pids.contains(&child.pid()));
    assert!(!pids.contains(&own.pid()));
    assert_eq!(
        small(&state_dir, 50, 300).wait(|| Ok(vec![])).unwrap(),
        "no other build\n"
    );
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

fn at(pid: u32, ppid: u32, command: &str) -> Process {
    Process {
        pid,
        ppid,
        command: command.into(),
    }
}

fn waited_on_in(state_dir: &StateDir, all: Vec<Process>) -> Vec<u32> {
    let others = BuildWait::word(state_dir).others(all);
    others.iter().map(|one| one.process.pid).collect()
}

fn waited_on(all: Vec<Process>) -> Vec<u32> {
    waited_on_in(&StateDir::new("/s/a/state"), all)
}

fn builds_of(hosts: &[&str]) -> Vec<Process> {
    let mut all = vec![
        at(100, 1, HOST),
        at(101, 100, "claude"),
        at(std::process::id(), 101, "ticket-workflow wait-build"),
    ];
    for (pid, host) in (200..).step_by(100).zip(hosts) {
        all.push(at(pid, 1, host));
        all.push(at(pid + 1, pid, &format!("java {LAUNCHER}")));
    }
    all
}

#[test]
fn a_build_counts_only_under_a_host_of_the_same_state_folder() {
    let host = |folder: &str| {
        format!("/Users/x/bin/pr-watch-session fix-2 --state-dir {folder} --job fix -- claude")
    };
    let both = builds_of(&[&host("/s/a/state"), &host("/s/dev/state")]);
    assert_eq!(waited_on(both), [201]);
    let slash = builds_of(&[&host("/s/a/state/"), &host("/s/a/state2")]);
    assert_eq!(waited_on(slash), [201]);
    let spaced = builds_of(&[&host("/s/my own/state"), &host("/s/my")]);
    assert_eq!(
        waited_on_in(&StateDir::new("/s/my own/state"), spaced),
        [201]
    );
}

#[test]
fn a_build_under_a_host_whose_folder_cannot_be_read_counts() {
    let host = "/Users/x/bin/pr-watch-session fix-2 --job fix -- claude --state-dir /s/dev/state";
    assert_eq!(waited_on(builds_of(&[host])), [201]);
}

#[test]
fn a_build_under_the_installed_app_counts_though_its_folder_holds_a_space() {
    let host = "/Applications/PR Watch.app/Contents/Resources/bin/pr-watch-session fix-2 --state-dir /s/a/state --job fix -- claude";
    assert_eq!(waited_on(builds_of(&[host])), [201]);
}

#[cfg(unix)]
#[test]
fn a_link_to_the_state_folder_is_the_same_folder() {
    let root = fresh_dir("prw-build-wait-link");
    let real = root.join("state");
    std::fs::create_dir_all(&real).unwrap();
    let link = root.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let host = another_host(&StateDir::new(link)).command;
    assert_eq!(
        waited_on_in(&StateDir::new(real), builds_of(&[&host])),
        [201]
    );
}

#[test]
fn a_windows_folder_is_the_same_whatever_its_case_and_slashes() {
    let host = r#"pr-watch-session fix-2 --state-dir "C:\Users\A B\.pr-watch" --job fix -- claude"#;
    let folder = HostCommand::read(host).unwrap().state_dir.unwrap();
    let same =
        |other: &str| HostPath::same_for(System::Windows, Path::new(folder), Path::new(other));
    assert!(same("c:/users/a b/.pr-watch/"));
    assert!(!same(r"C:\Users\A B\.pr-watch-dev"));
}

#[test]
fn a_wait_names_the_session_that_builds_and_the_one_that_waits() {
    let own = "/x/pr-watch-session fix-1 --state-dir /s/a/state --job fix -- claude";
    let other = "/x/pr-watch-session API-7-orders --state-dir /s/a/state --job build -- claude";
    let mut all = builds_of(&[other]);
    all[0] = at(100, 1, own);
    let state_dir = StateDir::new("/s/a/state");
    let waits: Vec<Wait> = BuildWait::word(&state_dir)
        .others(all)
        .into_iter()
        .map(|one| one.wait)
        .collect();
    assert_eq!(
        waits,
        [Wait::Build {
            of: Some("API-7-orders".into()),
            waiter: Some("fix-1".into())
        }]
    );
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

#[test]
fn the_program_of_a_command_is_its_name_with_no_folder() {
    assert_eq!(BuildWait::program("/usr/bin/java -version"), "java");
    assert_eq!(BuildWait::program("./gradlew test"), "./gradlew");
    assert_eq!(BuildWait::program(""), "");
}
