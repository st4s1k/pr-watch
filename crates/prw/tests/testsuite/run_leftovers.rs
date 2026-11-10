//! What a test run leaves in the temp folder ends with the run: the `prw-alone-<pid>` folder goes with its sandbox, and
//! the testkit's sweep removes the folders of a dead test process and ends the sessions it started. A folder whose
//! owner still runs stays, and so does every folder when the process list cannot be read.
use crate::common::{wait, World, CONFIG, PRW};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use testkit::{processes, sweep, Process, Sandbox};

/// Where the waiting child writes its sandbox folder and its host's pid.
const FILE: &str = "PRW_LEFTOVERS_FILE";

/// The pid of a process that has ended.
fn dead_pid() -> u32 {
    let mut child = Command::new(PRW).arg("version").spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();
    pid
}

/// A folder inside the sandbox that stands for the temp folder, with one folder named for a dead pid and one for a
/// live one.
fn temp_with(s: &Sandbox, name: impl Fn(u32) -> String) -> (PathBuf, PathBuf, PathBuf) {
    let temp = s.root().join("temp");
    let (dead, live) = (
        temp.join(name(dead_pid())),
        temp.join(name(std::process::id())),
    );
    for folder in [&dead, &live] {
        fs::create_dir_all(folder.join("state")).unwrap();
    }
    (temp, dead, live)
}

fn listed(pid: u32) -> bool {
    processes().is_some_and(|all| all.iter().any(|one| one.pid == pid))
}

fn children(of: u32) -> Vec<Process> {
    let all = processes().expect("the process list");
    all.into_iter().filter(|one| one.ppid == of).collect()
}

#[test]
fn an_alone_prw_folder_goes_with_its_sandbox() {
    let s = Sandbox::alone(PRW);
    let root = s.root().to_path_buf();
    assert!(root.join("alone").join("prw").is_file());
    assert_eq!(s.prw(&["version"]).code, 0);
    drop(s);
    assert!(!root.exists(), "the sandbox and its alone folder are gone");
    let old = env::temp_dir().join(format!("prw-alone-{}", std::process::id()));
    assert!(!old.exists(), "no folder of its own in the temp folder");
}

#[test]
fn an_alone_folder_of_a_dead_process_is_swept_and_a_live_one_stays() {
    let s = Sandbox::new(PRW);
    let (temp, dead, live) = temp_with(&s, |pid| format!("prw-alone-{pid}"));
    let swept = sweep(&temp, processes);
    assert_eq!(swept, vec![dead.clone()], "only the dead owner's folder");
    assert!(!dead.exists(), "the dead owner's folder is gone");
    assert!(live.exists(), "the live owner's folder stays");
}

#[test]
fn a_sandbox_folder_of_a_dead_process_is_swept_and_a_live_one_stays() {
    let s = Sandbox::new(PRW);
    let (temp, dead, live) = temp_with(&s, |pid| format!("prw-sandbox-{pid}-3"));
    let other = temp.join(format!("prw-sandbox-{}-notes", dead_pid()));
    fs::create_dir_all(&other).unwrap();
    let swept = sweep(&temp, processes);
    assert_eq!(swept, vec![dead.clone()], "only the dead owner's folder");
    assert!(!dead.exists(), "the dead owner's folder is gone");
    assert!(live.exists(), "the live owner's folder stays");
    assert!(other.exists(), "a name with no number stays");
}

#[test]
fn an_owner_check_that_fails_keeps_the_folder() {
    let s = Sandbox::new(PRW);
    let (temp, dead, live) = temp_with(&s, |pid| format!("prw-sandbox-{pid}-0"));
    assert!(sweep(&temp, || None).is_empty());
    assert!(dead.exists() && live.exists(), "nothing is removed");
}

#[test]
fn a_killed_test_process_leaves_no_session() {
    let s = Sandbox::new(PRW);
    let file = s.root().join("waiting.txt");
    let temp = env::temp_dir(); // the real one: a session cannot start under a longer path
    let mut child = Command::new(env::current_exe().unwrap())
        .args([
            "run_leftovers::a_world_that_waits",
            "--exact",
            "--ignored",
            "--nocapture",
        ])
        .env(FILE, &file)
        .spawn()
        .unwrap();
    let ends = std::time::Instant::now() + Duration::from_secs(60);
    while !file.exists() && std::time::Instant::now() < ends {
        std::thread::sleep(Duration::from_millis(50));
    }
    let told = fs::read_to_string(&file).unwrap_or_default();
    child.kill().unwrap();
    child.wait().unwrap();
    let mut lines = told.lines();
    let root = PathBuf::from(lines.next().expect("the child's sandbox folder"));
    let host: u32 = lines.next().expect("the host's pid").parse().unwrap();
    assert!(root.starts_with(&temp), "{root:?}");

    // the killed process left its folder, its host and the host's program
    assert!(root.exists() && listed(host), "the host outlives its test");
    let programs = children(host);
    assert!(!programs.is_empty(), "the host runs a program");

    // a sweep that cannot read the process list touches nothing
    sweep(&temp, || None);
    assert!(root.exists() && listed(host), "an unknown owner is kept");

    sweep(&temp, processes); // another run's sweep may take it first: only the end counts
    assert!(!root.exists(), "the dead owner's sandbox is gone");
    let ended = wait_5s(|| !listed(host) && programs.iter().all(|one| !listed(one.pid)));
    assert!(ended, "the host and its program have ended");
}

fn wait_5s(mut done: impl FnMut() -> bool) -> bool {
    let ends = std::time::Instant::now() + Duration::from_secs(5);
    while std::time::Instant::now() < ends {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// Not a test of its own: `a_killed_test_process_leaves_no_session` starts it, reads its file and kills it.
#[test]
#[ignore = "the child of a_killed_test_process_leaves_no_session"]
fn a_world_that_waits() {
    let Some(file) = env::var_os(FILE) else {
        return;
    };
    let w = World::new(CONFIG);
    let folder = w.folder("orders-121");
    w.start(
        "fix121",
        "fix",
        &[
            "--repo",
            "orders",
            "--pr",
            "121",
            "--ticket",
            "API-1",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    w.launched("fix121"); // its program runs
    let host = w.session("API-1-orders-121-fix").expect("a host")["pid"]
        .as_u64()
        .unwrap();
    let whole = Path::new(&file).with_extension("part");
    fs::write(&whole, format!("{}\n{host}\n", w.s.root().display())).unwrap();
    fs::rename(&whole, &file).unwrap();
    assert!(!wait(|| false), "killed long before");
}
