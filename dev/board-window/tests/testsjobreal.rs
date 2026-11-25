// The tests job's world on a real git and a real queue folder (src/testsjob/world.rs): a made-up clone with a bare origin in a
// temp folder. A stale index.lock that no git holds is removed and the checkout tried once more, a bug item lands in the tests
// queue folder, the marks and the state file are written where the devboard reads them, a ticket session's wait ends the whole
// process group of a run, and so does the job's own end; a run holds the one cargo lock, and its doctests count. They were
// runner/ts/tests/testsreal.test.mjs, gitlock.test.mjs, cargolock.test.mjs and the runYielding tests of macworld.test.mjs. Cargo is
// a made-up script; no tmux and no `prw` runs, and nothing of this Mac's is read or written.
#[path = "common/queueworld.rs"]
mod queueworld;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::macwait::MacWait;
use prw_dev::ship::suite::Suite;
use prw_dev::ship::world::Real as Ship;
use prw_dev::testsjob::bugs::{BugWorld, Failed};
use prw_dev::testsjob::sonarlook::SonarWorld;
use prw_dev::testsjob::state::Step;
use prw_dev::testsjob::suite::Ran;
use prw_dev::testsjob::world::Real;
use prw_dev::testsjob::yielding::Yielding;
use prw_dev::testsjob::{JobWorld, TestsJob, TestsWorld};
use queueworld::*;
use serde_json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

fn real_of(w: &World) -> Real {
    let mut ship = Ship::on(queue_of(&w.clone), Lane::of("", "", "", ""));
    ship.work = w.tmp.join("work");
    ship.loud = false;
    Real::on(ship)
}

fn commit(w: &World, file: &str) -> String {
    fs::write(w.clone.join(file), file).unwrap();
    git(&w.clone, &["add", "-A"]);
    git(&w.clone, &["commit", "-q", "-m", file]);
    git(&w.clone, &["rev-parse", "HEAD"])
}

// gitlock.test.mjs and testsreal.test.mjs: a git that was killed left the lock (2026-10-09, v1.126.0 went untested)
#[test]
fn a_stale_index_lock_that_no_git_holds_is_removed() {
    let w = ready("tests-lock");
    let mut real = real_of(&w);
    let first = commit(&w, "a.txt");
    assert_eq!(real.checkout(&first), ""); // the folder is made at its first use
    let test = w.tmp.join("work/test");
    assert_eq!(git(&test, &["rev-parse", "HEAD"]), first);
    assert!(real.index_lock().is_none());

    let lock = PathBuf::from(git(
        &test,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "index.lock",
        ],
    ));
    let second = commit(&w, "b.txt");
    fs::write(&lock, "").unwrap();
    let young = real.index_lock().unwrap();
    assert_eq!((young.minutes, young.held), (0, false));
    assert!(TestsJob::checkout(&mut real, &second, "v1.0.1").contains("index.lock")); // too young: it stays, the next look tries again
    assert!(lock.exists());

    fs::File::options()
        .write(true)
        .open(&lock)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(11 * 60))
        .unwrap();
    assert_eq!(real.index_lock().unwrap().minutes, 11);
    assert_eq!(TestsJob::checkout(&mut real, &second, "v1.0.1"), "");
    assert_eq!(git(&test, &["rev-parse", "HEAD"]), second);
    assert!(!lock.exists());
    assert!(log(&w.q).contains(
        "tests v1.0.1: removed an index.lock of 11 min in ../pr-watch-work/test that no git held"
    ));

    fs::write(&lock, "").unwrap(); // a lock a git holds is never removed: a process has it open, or a git works in the folder
    let open = fs::File::open(&lock).unwrap();
    assert!(
        real.index_lock().unwrap().held,
        "a process has the lock open"
    );
    drop(open);
    assert!(!real.index_lock().unwrap().held);
    let mut works = Command::new("/usr/bin/git")
        .arg("-C")
        .arg(&test)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let held = (0..50).any(|_| {
        std::thread::sleep(Duration::from_millis(100)); // git moves into the folder a moment after it starts
        real.index_lock().unwrap().held
    });
    drop(works.stdin.take()); // its input ends: it ends
    works.wait().unwrap();
    assert!(held, "a git works in the folder");
    assert!(!real.index_lock().unwrap().held);
}

// testsreal.test.mjs: the item, the marks and the state file, where the runners and the devboard read them
#[test]
fn a_bug_item_lands_in_the_tests_queue_folder() {
    let w = ready("tests-item");
    let mut real = real_of(&w);
    let state = w.q.tools.join("state");
    let item = Failed {
        test: "prw::testsuite::status::the_x".into(),
        error: "boom".into(),
    }
    .bug_item("v1.2.3", "2026-10-07 14:41");
    let (ok, said) = real.add(&item, "tests");
    assert!(ok && said.starts_with("tests place 1 of 1"), "{said}");
    assert_eq!(
        files(&w.q, "tests"),
        ["bug-prw-testsuite-status-the-x.json"]
    );
    assert_eq!(
        last(&w),
        "added: prw::testsuite::status::the_x fails on v1.2.3."
    ); // on origin's queue branch
    assert!(real
        .queue()
        .contains("**prw::testsuite::status::the_x fails on v1.2.3.**"));
    let (again, why) = real.add(&item, "tests");
    assert!(
        !again && why.starts_with("not queued: already queued as"),
        "{why}"
    );

    real.flaky("2026-10-07 14:41 abc1234 prw::m::t\n");
    assert_eq!(
        real.flaky_log().trim(),
        "2026-10-07 14:41 abc1234 prw::m::t"
    );
    real.tests_job(Step::Running, "v1.2.3", "nightly");
    real.sonar_line("2 new queued, 5 maintainability");
    let file: Value =
        serde_json::from_str(&fs::read_to_string(state.join("tests-job.json")).unwrap()).unwrap();
    assert_eq!(
        (&file["state"], &file["tag"], &file["kind"], &file["sonar"]),
        (
            &"running".into(),
            &"v1.2.3".into(),
            &"nightly".into(),
            &"2 new queued, 5 maintainability".into()
        )
    );
    assert!(!state.join("tests-job.json.tmp").exists());

    assert_eq!(real.scanned_tag(), String::new());
    real.scanned("v1.2.3");
    assert_eq!(real.scanned_tag(), "v1.2.3");
    assert_eq!(
        fs::read_to_string(state.join(".scanned-tag")).unwrap(),
        "v1.2.3\n"
    );

    assert!(!real.stopped() && !real.paused());
    fs::write(
        state.join("holds.json"),
        r#"{"paused": {"suite": "2026-10-07T14:00:00"}}"#,
    )
    .unwrap();
    assert!(real.paused()); // the job's own Pause
    fs::write(state.join("holds.json"), r#"{"paused": {"bugs": "x"}}"#).unwrap();
    assert!(!real.paused()); // another runner's is not its own
    fs::write(state.join("holds.json"), r#"{"paused": {"all": "x"}}"#).unwrap();
    assert!(real.paused());
    fs::write(state.join("STOPPED"), "14:00 after\n").unwrap();
    assert!(real.stopped());
    let began = Instant::now();
    real.nap(120); // Stop ends a nap at once
    assert!(began.elapsed() < Duration::from_secs(5));
    assert!(real.slept() >= 0.0 && real.seconds() > 1.0e9);
    assert_eq!(
        real.suite_log("abc1234def"),
        w.q.tools
            .join("sessions/suite-abc1234.log")
            .display()
            .to_string()
    );
}

fn made_up_cargo(home: &Path) {
    let (lock, ends) = (
        home.join("prw-test.lock").display().to_string(),
        home.display().to_string(),
    );
    let body = format!("#!/bin/sh\necho \"cargo $*\"\n[ -d '{lock}' ] && echo \"lock held by $(cat '{lock}/pid')\"\ncase \"$1\" in\n  nextest) exit \"$(cat '{ends}/nextest')\" ;;\n  test) exit \"$(cat '{ends}/doc')\" ;;\n  *) exit 9 ;;\nesac\n");
    fs::create_dir_all(home.join("bin")).unwrap();
    fs::write(home.join("bin/cargo"), body).unwrap();
    fs::set_permissions(home.join("bin/cargo"), fs::Permissions::from_mode(0o755)).unwrap();
}

// cargolock.test.mjs and testsreal.test.mjs: one full suite at a time on this Mac; a doctest that fails is a failure
#[test]
fn a_run_holds_the_cargo_lock_and_the_doctests_count() {
    let w = ready("tests-run");
    let mut real = real_of(&w);
    fs::write(w.clone.join("Cargo.toml"), "[workspace]\nmembers = []\n").unwrap(); // a run starts in the checkout's workspace
    let sha = commit(&w, "a.txt");
    assert_eq!(real.checkout(&sha), "");
    let home = w.tmp.join("cargo");
    real.cargo = home.clone();
    let suite = real.suite_log(&sha);
    let none = real.run(&[], 4, &suite);
    assert!(
        matches!(&none, Ran::Done { status: 127, lines } if lines.len() == 1 && lines[0].ends_with("cargo/bin/cargo: not found")),
        "no cargo: said, no run"
    );

    made_up_cargo(&home);
    let held = format!("lock held by {}", std::process::id());
    let mut release = |nextest: &str, doc: &str| {
        fs::write(home.join("nextest"), nextest).unwrap();
        fs::write(home.join("doc"), doc).unwrap();
        let ended = real.release_suite(&sha);
        assert!(!home.join("prw-test.lock").exists(), "let go after the run");
        (
            ended,
            fs::read_to_string(&suite)
                .unwrap()
                .lines()
                .map(String::from)
                .collect::<Vec<_>>(),
        )
    };
    let whole = [
        "cargo nextest run --no-fail-fast --test-threads 4 --workspace",
        &held,
        "cargo test --doc --workspace",
        &held,
    ]
    .map(String::from);
    assert_eq!(release("0", "0"), (Suite::Green, whole.to_vec())); // the lock is this process's through the checkout and both steps
    assert!(
        matches!(release("0", "5").0, Suite::Red { .. }),
        "a doctest that fails fails the run"
    );
    assert!(
        matches!(release("3", "0").0, Suite::Red { .. }),
        "the first status that is not 0"
    );
    fs::write(home.join("nextest"), "3").unwrap();
    fs::write(home.join("doc"), "0").unwrap();
    let Ran::Done { status, lines } = real.run(&words(&["prw::m::t", "core::t"]), 4, &suite) else {
        panic!("nobody waits")
    };
    let alone = (status, lines);
    assert_eq!(alone, (3, vec!["cargo nextest run --no-fail-fast --test-threads 4 --workspace -E package(=prw) & (test(=m::t) | test(=t)) | package(=core) & (test(=t))".to_string()])); // a rerun by name: no doctests, and no lock of its own
    assert!(
        !log(&w.q).contains("waits"),
        "nobody held the lock: no wait is said"
    );
}

fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only asks whether the process is there
    unsafe { libc::kill(pid, 0) == 0 }
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

// macworld.test.mjs: the run has its own process group, so a wait stops what it started too
#[test]
fn a_waiting_ticket_ends_the_whole_group_of_the_run() {
    let tmp =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("tests-yield-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let log = tmp.join("sessions/run.log");
    let every = Duration::from_millis(100);

    let ended = Yielding::run(
        &log,
        &tmp,
        &words(&["/bin/sh", "-c", "echo one; echo two >&2; exit 3"]),
        &mut Vec::new,
        every,
        false,
    );
    assert!(
        matches!(&ended, Ran::Done { status: 3, lines } if lines == &["one", "two"]),
        "its status and its log's lines"
    );
    let more = Yielding::run(
        &log,
        &tmp,
        &words(&["/bin/sh", "-c", "echo three"]),
        &mut Vec::new,
        every,
        true,
    );
    assert!(
        matches!(&more, Ran::Done { status: 0, lines } if lines == &["one", "two", "three"]),
        "added to the log"
    );
    let none = Yielding::run(
        &log,
        &tmp,
        &words(&["/no/such/program"]),
        &mut Vec::new,
        every,
        false,
    );
    assert!(
        matches!(&none, Ran::Done { status: 127, lines } if lines == &["/no/such/program: did not start"])
    );

    let mut asked = 0;
    let mut waits = || {
        asked += 1;
        if asked < 3 {
            vec![]
        } else {
            vec![MacWait {
                pid: 1,
                since: None,
                folder: "/w/PRJ-1".into(),
                key: Some("PRJ-1".into()),
            }]
        }
    };
    let began = Instant::now();
    let script = "sleep 60 & echo $! > child.pid; wait";
    let ran = Yielding::run(
        &log,
        &tmp,
        &words(&["/bin/sh", "-c", script]),
        &mut waits,
        every,
        false,
    );
    assert!(
        matches!(&ran, Ran::Yielded(list) if list.len() == 1 && list[0].key.as_deref() == Some("PRJ-1"))
    );
    assert!(
        began.elapsed() < Duration::from_secs(9),
        "ended by the wait, before the kill"
    );
    let child: i32 = fs::read_to_string(tmp.join("child.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let gone = (0..50).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        !alive(child)
    });
    assert!(gone, "the sleep the run started ended with it");
    fs::remove_dir_all(&tmp).unwrap();
}

const AS_JOB: &str = "PRW_TEST_RUN_AS_JOB"; // set: this test is the made-up tests job, in that folder

// macworld.test.mjs: a suite left running outside the watchdog's view (its tmux session killed, the board's Stop)
#[test]
fn the_run_ends_with_the_job() {
    let script = "sleep 60 & echo $! > child.pid; wait";
    if let Some(dir) = std::env::var_os(AS_JOB).map(PathBuf::from) {
        Yielding::run(
            &dir.join("s.log"),
            &dir,
            &words(&["/bin/sh", "-c", script]),
            &mut Vec::new,
            Duration::from_secs(10),
            false,
        );
        return; // one run that nobody waits for: it ends only when the job does
    }
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("tests-job-ends-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let mut job = Command::new(std::env::current_exe().unwrap());
    job.args(["--exact", "the_run_ends_with_the_job", "--nocapture"])
        .env(AS_JOB, &tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut job = job.spawn().unwrap();
    let started = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        fs::read_to_string(tmp.join("child.pid")).is_ok_and(|pid| !pid.trim().is_empty())
    });
    assert!(started, "the run started");
    let child: i32 = fs::read_to_string(tmp.join("child.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(alive(child));
    // SAFETY: SIGHUP to the made-up job this test started
    unsafe { libc::kill(job.id() as i32, libc::SIGHUP) };
    assert_eq!(job.wait().unwrap().signal(), Some(libc::SIGHUP)); // the job ends as it would
    let gone = (0..200).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        !alive(child)
    });
    assert!(gone, "the run, in its own group, ended with the job");
    fs::remove_dir_all(&tmp).unwrap();
}
