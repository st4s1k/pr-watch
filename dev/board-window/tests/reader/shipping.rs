use jiff::Timestamp;
use prw_dev::reader::shipping::*;
use prw_dev::reader::stages;
use prw_dev::reader::Kept;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Temp {
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "prw-dev-shipping-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create tempdir");
        Temp(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?} failed");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn commit(dir: &Path, file: &str, subject: &str) -> String {
    std::fs::write(dir.join(file), subject).expect("write file");
    git(dir, &["add", file]);
    git(dir, &["commit", "-q", "-m", subject]);
    git(dir, &["rev-parse", "--short=7", "HEAD"])
}

fn repo_with_two_commits() -> (Temp, String, String) {
    let dir = Temp::new();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    git(dir.path(), &["config", "user.name", "Test"]);
    git(dir.path(), &["config", "user.email", "test@example.com"]);
    let first = commit(dir.path(), "a.txt", "Repos and rules shows each rule group");
    let second = commit(dir.path(), "b.txt", "Fix profile test on main");
    (dir, first, second)
}

#[test]
fn red_release_suite_names_wait_and_owner() {
    let (dir, first, _) = repo_with_two_commits();
    let lines: Vec<String> = [
        "2026-12-04 13:10  start: Repos and rules shows each rule group".to_string(),
        format!("2026-12-04 13:10  {first} passes its changed files' tests"),
        format!("2026-12-04 13:10  pushed {first} to main"),
        format!("2026-12-04 13:26  suite {first} (16 min): failed prw-window - rerunning 2, 4 at a time"),
        format!("2026-12-04 13:26  release waits: the suite on {first} is red: 2 failures, queued in the tests lane"),
        "2026-12-04 16:30  release waits for 1 tests-lane item of the red suite".to_string(),
    ]
    .into();
    let mut kept = Kept::default();
    let ship = read(
        &mut kept,
        dir.path(),
        &lines,
        None,
        None,
        true,
        Timestamp::now(),
    )
    .expect("read")
    .expect("ship");
    assert_eq!(ship.push, StageState::Done);
    assert_eq!(ship.check, StageState::Failed);
    assert!(ship.shipping());
    let stage = stages::check(&ship, "", "", false).expect("check stage");
    assert_ne!(stage.detail, "failed");
    assert!(
        stage.detail.contains(&first),
        "expected commit in detail: {}",
        stage.detail
    );
    assert!(
        stage.detail.contains("waits for 1 tests item"),
        "expected wait count in detail: {}",
        stage.detail
    );
    assert!(
        stage.detail.contains("tests runner"),
        "expected owner in detail: {}",
        stage.detail
    );
}

#[test]
fn later_green_suite_and_release_leaves_in_flight() {
    let (dir, first, second) = repo_with_two_commits();
    let lines: Vec<String> = [
        "2026-12-04 13:10  start: Repos and rules shows each rule group".to_string(),
        format!("2026-12-04 13:10  {first} passes its changed files' tests"),
        format!("2026-12-04 13:10  pushed {first} to main"),
        format!("2026-12-04 13:26  suite {first} (16 min): failed prw-window - rerunning 2, 4 at a time"),
        "2026-12-04 16:30  release waits for 1 tests-lane item of the red suite".to_string(),
        format!("2026-12-04 17:00  suite {second}: ALL CHECKS PASSED (Ran 100 tests) · 12 min"),
        "2026-12-04 17:01  released v1.2.3".to_string(),
    ]
    .into();
    let mut kept = Kept::default();
    let ship = read(
        &mut kept,
        dir.path(),
        &lines,
        None,
        None,
        true,
        Timestamp::now(),
    )
    .expect("read")
    .expect("ship");
    assert_eq!(ship.check, StageState::Done);
    assert_eq!(ship.push, StageState::Done);
    assert_eq!(ship.release, StageState::Done);
    assert_eq!(ship.version, "v1.2.3");
    assert!(!ship.shipping());
}

#[test]
fn step_of_and_step_words_name_train_wait_and_linux_ci() {
    let (dir, first, _) = repo_with_two_commits();
    let now = "2026-12-04T13:11:00"
        .parse::<jiff::civil::DateTime>()
        .unwrap()
        .to_zoned(jiff::tz::TimeZone::system())
        .unwrap()
        .timestamp();
    let run = ShipRun {
        sha: first.clone(),
        secs: 60,
        pid: "1".to_string(),
    };
    let train_lines: Vec<String> = [
        "2026-12-04 13:10  start: Repos and rules shows each rule group".to_string(),
        format!("2026-12-04 13:10  {first} parses"),
        format!("2026-12-04 13:10  {first} waits for the merge train"),
    ]
    .into();
    let mut kept = Kept::default();
    let ship = read(
        &mut kept,
        dir.path(),
        &train_lines,
        None,
        Some(&run),
        true,
        now,
    )
    .expect("read train")
    .expect("ship train");
    assert_eq!(ship.check, StageState::Running);
    assert_eq!(ship.step, "train");
    let stage = stages::check(&ship, "13:10", "", false).expect("check stage train");
    assert_eq!(stage.detail, "queued to ship · since 13:10");

    let ci_lines: Vec<String> = [
        "2026-12-04 13:10  start: Repos and rules shows each rule group".to_string(),
        format!("2026-12-04 13:10  {first} parses"),
        format!("2026-12-04 13:10  {first} pushes to Linux CI (ci/check/{first})"),
    ]
    .into();
    let ship = read(
        &mut kept,
        dir.path(),
        &ci_lines,
        None,
        Some(&run),
        true,
        now,
    )
    .expect("read ci")
    .expect("ship ci");
    assert_eq!(ship.check, StageState::Running);
    assert_eq!(ship.step, "linux ci");
    let stage = stages::check(&ship, "13:10", "", false).expect("check stage ci");
    assert_eq!(stage.detail, "Linux CI runs · since 13:10");

    let quick_lines = [
        ci_lines.as_slice(),
        &[format!("2026-12-04 13:11  {first} runs quick checks")],
    ]
    .concat();
    let ship = read(
        &mut kept,
        dir.path(),
        &quick_lines,
        None,
        Some(&run),
        true,
        now,
    )
    .expect("read quick")
    .expect("ship quick");
    assert_eq!(ship.step, "cargo");
}
