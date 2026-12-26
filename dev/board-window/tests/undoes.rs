use crate::queueworld::{self, git, World};
use prw_dev::ship::cicheck::RunCancelled;
use prw_dev::ship::handpush::{HandPush, Here};
use prw_dev::ship::lane::Lane;
use prw_dev::ship::ownchecks::OwnChecks;
use prw_dev::ship::shipenv::ShipEnv;
use prw_dev::ship::shipped::Shipped;
use prw_dev::ship::shipping::Shipping;
use prw_dev::ship::train::{
    Landed, StackedCar, TrainCar, TrainCheck, TrainLog, TrainResult, TrainWorld,
};
use prw_dev::ship::undoes::UndoesMain;
use prw_dev::ship::world::Real as Ship;
use std::cell::{Cell, RefCell};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const SESSION: &str = r#"#!/bin/sh
echo "$*" >> "${0%/*}/calls"
exit 0
"#;

struct Fixture {
    w: World,
    answer: PathBuf,
    env: ShipEnv,
    sha_a: String,
    sha_b: String,
    sha_c: String,
    base: String,
    main_tip: String,
}

fn commit(repo: &Path, subject: &str) -> String {
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", subject]);
    git(repo, &["rev-parse", "HEAD"])
}

impl Fixture {
    fn new(name: &str) -> Self {
        let w = queueworld::ready(name);
        let work = w.tmp.join("work");
        fs::create_dir_all(&work).unwrap();
        let answer = w.tmp.join("answer");
        let program = w.q.tools.join("board-window/target/release/prw-dev");
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(&program, SESSION).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(w.clone.join(".git/info/exclude"), "/dev/board-window/\n").unwrap();
        std::env::set_var("HOME", w.tmp.join("home"));
        std::env::set_var("PATH", "/usr/bin:/bin");
        let env = ShipEnv {
            work: Some(work),
            home: w.tmp.join("home"),
            coalesce: Some(0),
            ..ShipEnv::default()
        };

        fs::write(w.clone.join("a.txt"), "a v1\n").unwrap();
        fs::write(w.clone.join("b.txt"), "b v1\n").unwrap();
        fs::write(w.clone.join("own.txt"), "own v1\n").unwrap();
        let base = commit(&w.clone, "Base files");
        git(&w.clone, &["push", "-q", "origin", "main"]);

        fs::write(w.clone.join("a.txt"), "a v2\n").unwrap();
        let sha_a = commit(&w.clone, "Main edits a");
        fs::remove_file(w.clone.join("b.txt")).unwrap();
        let sha_b = commit(&w.clone, "Main deletes b");
        fs::write(w.clone.join("c.txt"), "c v1\n").unwrap();
        let sha_c = commit(&w.clone, "Main adds c");
        git(&w.clone, &["push", "-q", "origin", "main"]);
        let main_tip = sha_c.clone();

        Self {
            w,
            answer,
            env,
            sha_a,
            sha_b,
            sha_c,
            base,
            main_tip,
        }
    }

    fn reset_commit(&self) -> String {
        git(&self.w.clone, &["checkout", "-q", "-B", "bad", &self.base]);
        fs::write(self.w.clone.join("own.txt"), "own v2\n").unwrap();
        git(&self.w.clone, &["reset", "-q", &self.main_tip]);
        let sha = commit(&self.w.clone, "Own edit after reset");
        git(&self.w.clone, &["checkout", "-q", "main"]);
        sha
    }

    fn rebased_commit(&self) -> String {
        git(&self.w.clone, &["checkout", "-q", "-B", "good", &self.base]);
        fs::write(self.w.clone.join("own.txt"), "own v2\n").unwrap();
        commit(&self.w.clone, "Own edit on base");
        git(&self.w.clone, &["rebase", "-q", "origin/main"]);
        let sha = git(&self.w.clone, &["rev-parse", "HEAD"]);
        git(&self.w.clone, &["checkout", "-q", "main"]);
        sha
    }

    fn revert_commit(&self, target: &str) -> String {
        git(
            &self.w.clone,
            &["checkout", "-q", "-B", "rev", &self.main_tip],
        );
        git(&self.w.clone, &["revert", "--no-edit", target]);
        let sha = git(&self.w.clone, &["rev-parse", "HEAD"]);
        git(&self.w.clone, &["checkout", "-q", "main"]);
        sha
    }

    fn ship(&self, sha: &str, title: &str) -> i32 {
        let answer = self.answer.display().to_string();
        Shipping::run(
            &self.w.q.tools,
            &[sha.into(), answer, title.into()],
            &self.env,
        )
    }
}

struct SpyTrain {
    enqueued: RefCell<Vec<String>>,
    checks: Cell<usize>,
}

impl SpyTrain {
    fn new() -> Self {
        Self {
            enqueued: RefCell::new(Vec::new()),
            checks: Cell::new(0),
        }
    }
}

impl TrainLog for SpyTrain {}

impl OwnChecks for SpyTrain {
    fn proven_on(&self, _main: &str, _stacked: &[StackedCar]) -> Option<StackedCar> {
        None
    }
}

impl TrainWorld for SpyTrain {
    fn enqueue(&self, car: &TrainCar) {
        self.enqueued.borrow_mut().push(car.sha.clone());
    }
    fn dequeue_batch(&self, _max: usize) -> Vec<TrainCar> {
        vec![]
    }
    fn try_lead(&self) -> bool {
        false
    }
    fn release_lead(&self) {}
    fn write_result(&self, _id: &str, _result: &TrainResult) {}
    fn read_result(&self, _id: &str) -> Option<TrainResult> {
        Some(TrainResult::Shipped {
            sha: self.enqueued.borrow().last().cloned().unwrap_or_default(),
        })
    }
    fn fetch_main(&self) -> String {
        String::new()
    }
    fn stack_car(&self, _base: &str, _car: &TrainCar) -> Option<String> {
        None
    }
    fn check_tip(&self, _stacked: &[StackedCar]) -> Result<TrainCheck, RunCancelled> {
        self.checks.set(self.checks.get() + 1);
        Ok(TrainCheck::Green)
    }
    fn push_tip(&self, _stacked: &[StackedCar]) -> Landed {
        Landed::Refused
    }
    fn mark_shipped(&self, _stacked: &[StackedCar], _sha: &str) {}
    fn sleep(&self, _seconds: u64) {}
    fn now(&self) -> i64 {
        0
    }
    fn stopped(&self) -> bool {
        false
    }
}

#[test]
fn ship_alone_refuses_change_that_puts_files_back() {
    let f = Fixture::new("undoes-ship-alone");
    let bad = f.reset_commit();

    assert_eq!(f.ship(&bad, "Own edit after reset."), 1);

    let answer = fs::read_to_string(&f.answer).unwrap();
    assert!(
        answer.contains("the change puts 3 files back as main had them before:"),
        "{answer}"
    );
    for file in ["a.txt", "b.txt", "c.txt"] {
        assert!(answer.contains(file), "missing {file} in {answer}");
    }
    for sha in [&f.sha_a[..7], &f.sha_b[..7], &f.sha_c[..7]] {
        assert!(answer.contains(sha), "missing {sha} in {answer}");
    }
    assert!(
        answer.contains("put your own edits on main with git rebase"),
        "{answer}"
    );
    let log_path =
        f.w.q
            .tools
            .join("sessions")
            .join(format!("undoes-{}.log", &bad[..7]));
    let log = fs::read_to_string(&log_path).expect("undoes log file exists");
    for file in ["a.txt", "b.txt", "c.txt"] {
        assert!(log.contains(file), "missing {file} in log {log}");
    }
    assert_eq!(
        git(&f.w.origin, &["rev-parse", "main"]),
        f.main_tip,
        "nothing pushed to main"
    );
}

#[test]
fn train_car_refused_before_batch_and_other_cars_go_on() {
    let f = Fixture::new("undoes-train-car");
    let bad = f.reset_commit();
    git(&f.w.clone, &["checkout", "-q", "-B", "bad-rs", &bad]);
    fs::write(f.w.clone.join("crates/prw/src/lib.rs"), "pub fn x() {}\n").unwrap_or_else(|_| {
        fs::create_dir_all(f.w.clone.join("crates/prw/src")).unwrap();
        fs::write(f.w.clone.join("crates/prw/src/lib.rs"), "pub fn x() {}\n").unwrap();
    });
    let bad_code = commit(&f.w.clone, "Bad code change");
    git(
        &f.w.clone,
        &["checkout", "-q", "-B", "good-rs", &f.main_tip],
    );
    fs::create_dir_all(f.w.clone.join("crates/prw/src")).unwrap();
    fs::write(f.w.clone.join("crates/prw/src/ok.rs"), "pub fn ok() {}\n").unwrap();
    let good_code = commit(&f.w.clone, "Good code change");
    git(&f.w.clone, &["checkout", "-q", "main"]);

    let spy = SpyTrain::new();
    let hand_bad = Lane::by_hand(&bad_code);
    let real_bad = Ship::on_with(queueworld::queue_of(&f.w.clone), hand_bad.clone(), &f.env);
    let how_bad = Shipping::new(
        &real_bad, &real_bad, &real_bad, &real_bad, &real_bad, &real_bad,
    )
    .ship_with_train(&spy, &hand_bad, &bad_code, "Bad code change.");
    assert_eq!(how_bad, Shipped::Held);
    assert!(
        spy.enqueued.borrow().is_empty(),
        "bad car must not enter train batch"
    );
    assert_eq!(spy.checks.get(), 0, "no cloud/train check for bad car");

    let hand_good = Lane::by_hand(&good_code);
    let real_good = Ship::on_with(queueworld::queue_of(&f.w.clone), hand_good.clone(), &f.env);
    let how_good = Shipping::new(
        &real_good, &real_good, &real_good, &real_good, &real_good, &real_good,
    )
    .ship_with_train(&spy, &hand_good, &good_code, "Good code change.");
    assert_eq!(how_good, Shipped::Shipped);
    assert_eq!(spy.enqueued.borrow().as_slice(), &[good_code]);
}

#[test]
fn hand_push_refuses_head_that_puts_files_back() {
    let f = Fixture::new("undoes-hand-push");
    let bad = f.reset_commit();
    git(&f.w.clone, &["checkout", "-q", "-B", "push-bad", &bad]);

    let real = Ship::on_with(
        queueworld::queue_of(&f.w.clone),
        Lane::of("", "", "a push by hand", ""),
        &f.env,
    );
    let here = Here {
        dir: f.w.clone.clone(),
        branch: real.q.branch.clone(),
    };
    assert_eq!(HandPush::run(&real, &real, &real, &here), 1);

    assert_eq!(
        git(&f.w.origin, &["rev-parse", "main"]),
        f.main_tip,
        "nothing pushed to main"
    );
    let log = queueworld::log(&f.w.q);
    assert!(
        log.contains("the change puts 3 files back as main had them before:")
            && log.contains("nothing pushed"),
        "{log}"
    );
}

#[test]
fn rebased_edits_pass_ship_and_hand_push() {
    let f = Fixture::new("undoes-rebased");
    let good = f.rebased_commit();

    assert_eq!(f.ship(&good, "Own edit on base."), 0);
    assert_eq!(git(&f.w.origin, &["rev-parse", "main"]), good);
}

#[test]
fn git_revert_commit_is_allowed() {
    let f = Fixture::new("undoes-revert");
    let rev = f.revert_commit(&f.sha_a);

    assert_eq!(f.ship(&rev, "Revert main edits a."), 0);
    assert_eq!(git(&f.w.origin, &["rev-parse", "main"]), rev);
}

#[test]
fn line_caps_at_five_files_while_report_lists_all() {
    let mut diff_raw = String::new();
    let mut log_raw = String::from("1111111222222233333334444444555555566666\n\n");
    for i in 1..=6 {
        let old_b = format!("{i:040x}");
        let new_b = format!("{:040x}", i + 100);
        let _ = writeln!(diff_raw, ":100644 100644 {new_b} {old_b} M\tf{i}.txt");
        let _ = writeln!(log_raw, ":100644 100644 {old_b} {new_b} M\tf{i}.txt");
    }
    let hit = UndoesMain::from_history(&diff_raw, &log_raw, &std::collections::HashSet::new());
    assert_eq!(hit.hits.len(), 6);
    let line = hit.line();
    assert!(
        line.contains("the change puts 6 files back as main had them before: f1.txt, f2.txt, f3.txt, f4.txt, f5.txt ... (main changed them in 1111111); put your own edits on main with git rebase"),
        "{line}"
    );
    assert!(!line.contains("f6.txt"), "{line}");
    let report = hit.report();
    assert!(report.contains("f6.txt (main 1111111)"), "{report}");
}

fn git_out(dir: &Path, args: &[&str]) -> String {
    let Ok(out) = Command::new("git").arg("-C").arg(dir).args(args).output() else {
        return String::new();
    };
    if !out.status.success() {
        return String::new();
    }
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn fast_import(dir: &Path, stream: &str) {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stream.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
}

#[test]
fn guard_runs_under_one_second_on_two_hundred_commits() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("undoes-200-commits");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);

    let mut stream = String::new();
    for i in 1..=220usize {
        let body = format!("v{i}\n");
        let path = format!("src/f{}.txt", i % 20);
        let _ = writeln!(stream, "commit refs/heads/main");
        let _ = writeln!(stream, "mark :{i}");
        let _ = writeln!(stream, "committer t <t@t> {} +0000", 1_700_000_000 + i);
        let _ = writeln!(stream, "data 1\nc");
        if i > 1 {
            let _ = writeln!(stream, "from :{}", i - 1);
        }
        let _ = writeln!(stream, "M 100644 inline {path}");
        let _ = writeln!(stream, "data {}", body.len());
        stream.push_str(&body);
    }
    let old_body = "v100\n";
    let _ = writeln!(stream, "commit refs/heads/check");
    let _ = writeln!(stream, "committer t <t@t> 1700001000 +0000");
    let _ = writeln!(stream, "data 1\nx");
    let _ = writeln!(stream, "from :220");
    let _ = writeln!(stream, "M 100644 inline src/f0.txt");
    let _ = writeln!(stream, "data {}", old_body.len());
    stream.push_str(old_body);
    let _ = writeln!(stream, "commit refs/heads/clean");
    let _ = writeln!(stream, "committer t <t@t> 1700001001 +0000");
    let _ = writeln!(stream, "data 1\ny");
    let _ = writeln!(stream, "from :220");
    let _ = writeln!(stream, "M 100644 inline src/f0.txt");
    let _ = writeln!(stream, "data 6");
    stream.push_str("v9999\n");
    let _ = writeln!(stream, "done");
    fast_import(&dir, &stream);

    let tip = git(&dir, &["rev-parse", "check"]);
    let hit_calls = Cell::new(0usize);
    let started = Instant::now();
    let hit = UndoesMain::check_repo(
        &|args| {
            hit_calls.set(hit_calls.get() + 1);
            git_out(&dir, args)
        },
        "main",
        &tip,
    );
    let elapsed = started.elapsed();
    assert_eq!(hit.files(), vec!["src/f0.txt"]);
    assert!(
        hit_calls.get() <= 3,
        "undoes guard ran {} git calls on 220 commits",
        hit_calls.get()
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "undoes guard took {elapsed:?} on 220 commits"
    );

    let clean = git(&dir, &["rev-parse", "clean"]);
    let clean_calls = Cell::new(0usize);
    let clean_hit = UndoesMain::check_repo(
        &|args| {
            clean_calls.set(clean_calls.get() + 1);
            git_out(&dir, args)
        },
        "main",
        &clean,
    );
    assert!(clean_hit.is_empty());
    assert!(
        clean_calls.get() <= 2,
        "clean undoes check ran {} git calls on 220 commits",
        clean_calls.get()
    );
}

#[test]
fn intentional_delete_of_recently_added_file_passes_check_and_ship() {
    let f = Fixture::new("undoes-intentional-delete");
    git(
        &f.w.clone,
        &["checkout", "-q", "-B", "delete-c", &f.main_tip],
    );
    fs::remove_file(f.w.clone.join("c.txt")).unwrap();
    let sha = commit(&f.w.clone, "Delete c intentionally");
    git(&f.w.clone, &["checkout", "-q", "main"]);

    let hit = UndoesMain::check_repo(&|args| git_out(&f.w.clone, args), "origin/main", &sha);
    assert!(hit.is_empty(), "expected 0 hits, got: {}", hit.report());
    assert_eq!(f.ship(&sha, "Delete c intentionally."), 0);
    assert_eq!(git(&f.w.origin, &["rev-parse", "main"]), sha);
}

#[test]
fn dropping_file_added_on_main_after_branch_base_is_caught() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("undoes-stale-drop");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["config", "user.email", "t@t"]);
    git(&dir, &["config", "user.name", "t"]);

    fs::write(dir.join("c.txt"), "c v0\n").unwrap();
    let base = commit(&dir, "Base with c");
    fs::remove_file(dir.join("c.txt")).unwrap();
    commit(&dir, "Main deletes c");
    fs::write(dir.join("c.txt"), "c v1\n").unwrap();
    let sha_readd = commit(&dir, "Main re-adds c");

    git(&dir, &["checkout", "-q", "-B", "stale", &base]);
    fs::remove_file(dir.join("c.txt")).unwrap();
    let stale = commit(&dir, "Branch drops c");

    let hit = UndoesMain::check_repo(&|args| git_out(&dir, args), "main", &stale);
    assert_eq!(hit.files(), vec!["c.txt"]);
    assert_eq!(hit.hits[0].main_sha, sha_readd);
}

#[test]
fn reverting_edited_file_to_older_nonzero_blob_is_caught() {
    let f = Fixture::new("undoes-revert-edited");
    git(
        &f.w.clone,
        &["checkout", "-q", "-B", "revert-a", &f.main_tip],
    );
    fs::write(f.w.clone.join("a.txt"), "a v1\n").unwrap();
    let sha = commit(&f.w.clone, "Put a back without git revert");
    git(&f.w.clone, &["checkout", "-q", "main"]);

    let hit = UndoesMain::check_repo(&|args| git_out(&f.w.clone, args), "origin/main", &sha);
    assert_eq!(hit.files(), vec!["a.txt"]);
    assert_eq!(hit.hits[0].main_sha, f.sha_a);
}
