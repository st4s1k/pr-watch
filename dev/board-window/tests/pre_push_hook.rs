use prw_dev::githooks::GitHooks;
use prw_dev::ship::hold::{LockWorld, Step};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn home() -> PathBuf {
    let dir =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("pre-push-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn lock_for(pid: u32, note: &str, n: u32) -> PathBuf {
    let lock = home().join(format!("lock-{n}"));
    let _ = std::fs::remove_dir_all(&lock);
    std::fs::create_dir_all(&lock).unwrap();
    std::fs::write(lock.join("pid"), pid.to_string()).unwrap();
    std::fs::write(lock.join("for"), note).unwrap();
    lock
}

fn hook(lock: &PathBuf, reference: &str) -> Child {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_dev-git-hook"))
        .arg0("pre-push")
        .env("SHIP_LOCK", lock)
        .env("SHIP_LOCK_LOOK", "0.2")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(
        child.stdin.take().unwrap(),
        "refs/heads/x abc {reference} def"
    )
    .unwrap();
    child
}

fn code_within(mut child: Child, secs: f64) -> (Option<i32>, String) {
    let end = Instant::now() + Duration::from_secs_f64(secs);
    while Instant::now() < end {
        if let Some(status) = child.try_wait().unwrap() {
            let mut said = String::new();
            std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut said).unwrap();
            return (status.code(), said);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill().unwrap();
    let out = child.wait_with_output().unwrap();
    (None, String::from_utf8_lossy(&out.stderr).into_owned())
}

fn pid_in(lock: &Path) -> String {
    std::fs::read_to_string(lock.join("pid"))
        .unwrap()
        .trim()
        .to_string()
}

fn sleeper() -> Child {
    Command::new("sleep").arg("30").spawn().unwrap()
}

#[test]
fn a_push_to_main_waits_for_a_live_holder_and_says_what_for_once() {
    let mut other = sleeper();
    let lock = lock_for(
        other.id(),
        "the second Refactor runner: release v1.306.0",
        1,
    );
    let (code, said) = code_within(hook(&lock, "refs/heads/main"), 1.5);
    other.kill().unwrap();
    other.wait().unwrap();
    assert_eq!(code, None, "still waiting when the test stopped it");
    assert_eq!(said.lines().count(), 1, "{said}");
    assert!(
        said.contains("a push by hand waits for the second Refactor runner's release v1.306.0"),
        "{said}"
    );
}

#[test]
fn the_holders_own_push_passes_at_once_so_does_a_push_to_another_branch() {
    let mut other = sleeper();
    let mine = lock_for(std::process::id(), "the runner: release v1", 2);
    assert_eq!(code_within(hook(&mine, "refs/heads/main"), 5.0).0, Some(0));
    assert_eq!(pid_in(&mine), std::process::id().to_string());
    let queue = lock_for(other.id(), "the runner: release v2", 3);
    assert_eq!(
        code_within(hook(&queue, "refs/heads/queue"), 5.0).0,
        Some(0)
    );
    let runner = lock_for(other.id(), "the runner: release v3", 4);
    assert_eq!(
        code_within(hook(&runner, "refs/runner/lock"), 5.0).0,
        Some(0)
    );
    assert_eq!(pid_in(&queue), other.id().to_string());
    assert_eq!(pid_in(&runner), other.id().to_string());
    other.kill().unwrap();
    other.wait().unwrap();
}

#[test]
fn a_dead_holders_lock_and_no_lock_let_a_push_to_main_go() {
    let mut gone = Command::new("true").spawn().unwrap();
    gone.wait().unwrap();
    let dead = lock_for(gone.id(), "the runner: release v1", 5);
    assert_eq!(code_within(hook(&dead, "refs/heads/main"), 5.0).0, Some(0));
    assert_eq!(
        code_within(hook(&home().join("none"), "refs/heads/main"), 5.0).0,
        Some(0)
    );
}

#[test]
fn the_hook_takes_the_lock_under_its_parent_and_it_frees_when_that_ends() {
    use std::io::Write;
    let link = home().join("pre-push");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_dev-git-hook"), &link).unwrap();
    let lock = home().join("state-6/.ship.lock");
    let _ = std::fs::remove_dir_all(&lock);
    let mut shell = Command::new("sh")
        .args(["-c", "\"$0\"; true"])
        .arg(&link)
        .env("SHIP_LOCK", &lock)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(
        shell.stdin.take().unwrap(),
        "refs/heads/x abc refs/heads/main def"
    )
    .unwrap();
    let parent = shell.id().to_string();
    assert_eq!(code_within(shell, 5.0).0, Some(0));
    assert_eq!(pid_in(&lock), parent);
    assert_eq!(
        std::fs::read_to_string(lock.join("for")).unwrap(),
        "a push by hand: push to main\n"
    );
    let next = LockWorld {
        stopped: &String::new,
        alive: &|pid| pid.parse().is_ok_and(prw_dev::cmds::files::alive),
        sleep: &|_| panic!("the lock of an ended push is still held"),
        say: &|_| {},
        ahead: false,
    };
    let step = Step {
        who: "the runner",
        what: "queue change",
        next: "pushes the queue change",
    };
    next.hold(&lock, "99", &step);
    assert_eq!(pid_in(&lock), "99");
}

const SENT: &str = "01e2b7b65c0000000000000000000000000000aa";
const MOVED: &str = "bafeede8fb0000000000000000000000000000bb";

fn turn_of(
    name: &str,
    reference: &str,
    sent: &str,
    held: bool,
    main_now: &dyn Fn() -> String,
) -> (Result<(), prw_dev::Error>, PathBuf) {
    let lock = home().join(name);
    let _ = std::fs::remove_dir_all(&lock);
    if held {
        std::fs::create_dir_all(&lock).unwrap();
        std::fs::write(lock.join("pid"), "55").unwrap();
    }
    let to_main = reference == "refs/heads/main";
    let w = LockWorld {
        stopped: &String::new,
        alive: &|_| lock.exists(),
        sleep: &|_| {
            assert!(to_main, "a push not to main waited");
            std::fs::remove_dir_all(&lock).unwrap();
        },
        say: &|_| {},
        ahead: false,
    };
    let stdin = format!("refs/heads/x abc {reference} {sent}\n");
    let went = GitHooks::turn_for(&stdin, &lock, "99", "a push by hand", &w, main_now);
    (went, lock)
}

#[test]
fn a_push_that_waited_while_main_moved_stops_and_names_hand_push() {
    let (went, lock) = turn_of("turn-moved", "refs/heads/main", SENT, true, &|| {
        MOVED.into()
    });
    let said = went.unwrap_err().to_string();
    assert!(said.contains("prw-dev run hand-push"), "{said}");
    assert!(said.contains("01e2b7b to bafeede"), "{said}");
    assert!(!lock.exists());
}

#[test]
fn a_push_that_waited_while_main_stayed_goes_through() {
    let (went, lock) = turn_of("turn-stayed", "refs/heads/main", SENT, true, &|| {
        SENT.into()
    });
    assert!(went.is_ok());
    assert_eq!(pid_in(&lock), "99");
    let zeros = "0".repeat(40);
    let (went, _) = turn_of("turn-new", "refs/heads/main", &zeros, true, &|| {
        MOVED.into()
    });
    assert!(went.is_ok());
}

#[test]
fn a_push_that_waited_and_could_not_read_main_says_so_not_moved() {
    let (went, lock) = turn_of("turn-unread", "refs/heads/main", SENT, true, &|| {
        String::new()
    });
    let said = went.unwrap_err().to_string();
    assert!(said.contains("could not be read"), "{said}");
    assert!(said.contains("prw-dev run hand-push"), "{said}");
    assert!(!said.contains("moved"), "{said}");
    assert!(!lock.exists());
}

#[test]
fn a_push_that_did_not_wait_with_unreadable_main_goes_through() {
    let (went, _) = turn_of("turn-unread-free", "refs/heads/main", SENT, false, &|| {
        panic!("main was read")
    });
    assert!(went.is_ok());
}

#[test]
fn a_push_that_did_not_wait_never_reads_main() {
    let (went, _) = turn_of("turn-free", "refs/heads/main", SENT, false, &|| {
        panic!("main was read")
    });
    assert!(went.is_ok());
}

#[test]
fn a_push_not_to_main_never_waits_nor_compares() {
    let (went, lock) = turn_of("turn-queue", "refs/heads/queue", SENT, true, &|| {
        panic!("main was read")
    });
    assert!(went.is_ok());
    assert_eq!(pid_in(&lock), "55");
}

#[test]
fn ship_lock_for_sets_the_holder_label_on_the_lock() {
    use std::io::Write;
    let dir = home().join("for-bin");
    std::fs::create_dir_all(&dir).unwrap();
    let link = dir.join("pre-push");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_dev-git-hook"), &link).unwrap();
    let lock = home().join("state-7/.ship.lock");
    let _ = std::fs::remove_dir_all(&lock);
    let mut shell = Command::new("sh")
        .args(["-c", "\"$0\"; true"])
        .arg(&link)
        .env("SHIP_LOCK", &lock)
        .env("SHIP_LOCK_FOR", "the runner's release v1.3.0")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(
        shell.stdin.take().unwrap(),
        "refs/heads/x abc refs/heads/main def"
    )
    .unwrap();
    assert_eq!(code_within(shell, 5.0).0, Some(0));
    assert_eq!(
        std::fs::read_to_string(lock.join("for")).unwrap(),
        "the runner's release v1.3.0: push to main\n"
    );
}

fn git_in(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> String {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir).args(args);
    for (name, _) in std::env::vars() {
        if name.starts_with("GIT_") {
            cmd.env_remove(name);
        }
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn hook_in(
    dir: &Path,
    lock: &Path,
    local_sha: &str,
    remote_ref: &str,
    remote_sha: &str,
) -> (Option<i32>, String) {
    use std::io::Write;
    let words = dir.with_extension("words");
    std::fs::write(&words, "zorblax\n").unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_dev-git-hook"));
    cmd.arg0("pre-push")
        .current_dir(dir)
        .env("SHIP_LOCK", lock)
        .env("SHIP_LOCK_LOOK", "0.2")
        .env("PRW_STRINGS_FILE", &words)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped());
    for (name, _) in std::env::vars() {
        if name.starts_with("GIT_") {
            cmd.env_remove(name);
        }
    }
    let mut child = cmd.spawn().unwrap();
    writeln!(
        child.stdin.take().unwrap(),
        "refs/heads/x {local_sha} {remote_ref} {remote_sha}"
    )
    .unwrap();
    code_within(child, 5.0)
}

#[test]
fn pre_push_rejects_foreign_author_committer_and_claude_trailer() {
    let repo = home().join("author-check");
    let _ = std::fs::remove_dir_all(&repo);
    std::fs::create_dir_all(&repo).unwrap();
    let expected = "16061794+st4s1k@users.noreply.github.com";
    git_in(&repo, &["init", "-q", "-b", "main"], &[]);
    git_in(&repo, &["config", "user.name", "st4s1k"], &[]);
    git_in(&repo, &["config", "user.email", expected], &[]);
    std::fs::write(repo.join("a.txt"), "base\n").unwrap();
    git_in(&repo, &["add", "a.txt"], &[]);
    git_in(&repo, &["commit", "-q", "-m", "base"], &[]);
    let base = git_in(&repo, &["rev-parse", "HEAD"], &[]);
    let lock = home().join("author-lock");

    std::fs::write(repo.join("a.txt"), "foreign-author\n").unwrap();
    git_in(&repo, &["add", "a.txt"], &[]);
    git_in(
        &repo,
        &["commit", "-q", "-m", "foreign author"],
        &[("GIT_AUTHOR_EMAIL", "other@work.example")],
    );
    let bad_author = git_in(&repo, &["rev-parse", "HEAD"], &[]);
    let (code, said) = hook_in(&repo, &lock, &bad_author, "refs/heads/main", &base);
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("author email other@work.example"), "{said}");
    let (code, said) = hook_in(
        &repo,
        &lock,
        &bad_author,
        "refs/heads/ci/check/train",
        &base,
    );
    assert_eq!(code, Some(1), "{said}");
    let (code, _) = hook_in(&repo, &lock, &bad_author, "refs/heads/other", &base);
    assert_eq!(code, Some(0));

    git_in(&repo, &["reset", "-q", "--hard", &base], &[]);
    std::fs::write(repo.join("a.txt"), "foreign-committer\n").unwrap();
    git_in(&repo, &["add", "a.txt"], &[]);
    git_in(
        &repo,
        &["commit", "-q", "-m", "foreign committer"],
        &[("GIT_COMMITTER_EMAIL", "other@work.example")],
    );
    let bad_committer = git_in(&repo, &["rev-parse", "HEAD"], &[]);
    let (code, said) = hook_in(&repo, &lock, &bad_committer, "refs/heads/main", &base);
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("committer email other@work.example"),
        "{said}"
    );

    git_in(&repo, &["reset", "-q", "--hard", &base], &[]);
    std::fs::write(repo.join("a.txt"), "claude-trailer\n").unwrap();
    git_in(&repo, &["add", "a.txt"], &[]);
    git_in(
        &repo,
        &[
            "commit",
            "-q",
            "-m",
            "change\n\nCo-Authored-By: Claude <noreply@anthropic.com>",
        ],
        &[],
    );
    let bad_trailer = git_in(&repo, &["rev-parse", "HEAD"], &[]);
    let (code, said) = hook_in(
        &repo,
        &lock,
        &bad_trailer,
        "refs/heads/ci/check/ship",
        &base,
    );
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("AI attribution trailer"), "{said}");

    git_in(&repo, &["reset", "-q", "--hard", &base], &[]);
    std::fs::write(repo.join("a.txt"), "clean\n").unwrap();
    git_in(&repo, &["add", "a.txt"], &[]);
    git_in(&repo, &["commit", "-q", "-m", "clean change"], &[]);
    let clean = git_in(&repo, &["rev-parse", "HEAD"], &[]);
    let (code, said) = hook_in(&repo, &lock, &clean, "refs/heads/ci/check/train", &base);
    assert_eq!(code, Some(0), "{said}");
    let _ = std::fs::remove_dir_all(&repo);
    let _ = std::fs::remove_file(repo.with_extension("words"));
}

#[test]
fn replay_and_cherry_pick_reset_foreign_author_to_repo_user() {
    let repo = home().join("author-replay");
    let _ = std::fs::remove_dir_all(&repo);
    std::fs::create_dir_all(&repo).unwrap();
    let expected = "16061794+st4s1k@users.noreply.github.com";
    git_in(&repo, &["init", "-q", "-b", "main"], &[]);
    git_in(&repo, &["config", "user.name", "st4s1k"], &[]);
    git_in(&repo, &["config", "user.email", expected], &[]);
    std::fs::write(repo.join("a.txt"), "base\n").unwrap();
    git_in(&repo, &["add", "a.txt"], &[]);
    git_in(&repo, &["commit", "-q", "-m", "base"], &[]);
    let base = git_in(&repo, &["rev-parse", "HEAD"], &[]);

    git_in(&repo, &["checkout", "-q", "-b", "parked"], &[]);
    std::fs::write(repo.join("b.txt"), "parked\n").unwrap();
    git_in(&repo, &["add", "b.txt"], &[]);
    git_in(
        &repo,
        &["commit", "-q", "-m", "parked work"],
        &[
            ("GIT_AUTHOR_NAME", "Old Author"),
            ("GIT_AUTHOR_EMAIL", "old@work.example"),
        ],
    );
    let parked = git_in(&repo, &["rev-parse", "HEAD"], &[]);

    git_in(&repo, &["checkout", "-q", "main"], &[]);
    std::fs::write(repo.join("c.txt"), "main\n").unwrap();
    git_in(&repo, &["add", "c.txt"], &[]);
    git_in(&repo, &["commit", "-q", "-m", "main move"], &[]);

    git_in(&repo, &["checkout", "-q", "--detach", &parked], &[]);
    git_in(
        &repo,
        &[
            "rebase",
            "-q",
            "-f",
            "--exec",
            "git commit --amend --no-edit --reset-author --no-verify",
            "main",
        ],
        &[],
    );
    assert_eq!(
        git_in(&repo, &["log", "-1", "--format=%an|%ae"], &[]),
        format!("st4s1k|{expected}")
    );

    git_in(&repo, &["checkout", "-q", "--detach", &base], &[]);
    git_in(&repo, &["cherry-pick", &parked], &[]);
    git_in(
        &repo,
        &[
            "commit",
            "--amend",
            "--no-edit",
            "--reset-author",
            "--no-verify",
        ],
        &[],
    );
    assert_eq!(
        git_in(&repo, &["log", "-1", "--format=%an|%ae"], &[]),
        format!("st4s1k|{expected}")
    );
    let _ = std::fs::remove_dir_all(&repo);
}

#[test]
fn a_commit_with_a_forbidden_string_is_refused_on_each_branch_github_runs_and_a_clean_one_goes() {
    let repo = home().join("system-test-strings");
    let _ = std::fs::remove_dir_all(&repo);
    std::fs::create_dir_all(&repo).unwrap();
    git_in(&repo, &["init", "-q", "-b", "main"], &[]);
    git_in(&repo, &["config", "user.name", "st4s1k"], &[]);
    git_in(
        &repo,
        &["config", "user.email", "x@users.noreply.github.com"],
        &[],
    );
    std::fs::write(repo.join("a.txt"), "base\n").unwrap();
    git_in(&repo, &["add", "a.txt"], &[]);
    git_in(&repo, &["commit", "-q", "-m", "base"], &[]);
    let base = git_in(&repo, &["rev-parse", "HEAD"], &[]);
    let lock = home().join("system-test-lock");
    let nothing = "0000000000000000000000000000000000000000";
    let branches = [
        "refs/heads/windows-test/tools-x-1a2b3c4d",
        "refs/heads/linux-test/tools-x-1a2b3c4d",
        "refs/heads/ci/check/linux-test-tools-x-1a2b3c4d",
        "refs/heads/release-build/cut",
    ];

    std::fs::write(repo.join("a.txt"), "change\n").unwrap();
    git_in(&repo, &["add", "a.txt"], &[]);
    git_in(
        &repo,
        &["commit", "-q", "-m", "a zorblax in the words"],
        &[],
    );
    let bad = git_in(&repo, &["rev-parse", "HEAD"], &[]);
    for branch in branches {
        let (code, said) = hook_in(&repo, &lock, &bad, branch, nothing);
        assert_eq!(code, Some(1), "{branch}: {said}");
        assert!(said.contains("rejected"), "{branch}: {said}");
    }
    let (code, _) = hook_in(&repo, &lock, &bad, "refs/heads/other", nothing);
    assert_eq!(code, Some(0));

    git_in(&repo, &["reset", "-q", "--hard", &base], &[]);
    std::fs::write(repo.join("a.txt"), "clean\n").unwrap();
    git_in(&repo, &["add", "a.txt"], &[]);
    git_in(&repo, &["commit", "-q", "-m", "a clean change"], &[]);
    let clean = git_in(&repo, &["rev-parse", "HEAD"], &[]);
    for branch in branches {
        let (code, said) = hook_in(&repo, &lock, &clean, branch, nothing);
        assert_eq!(code, Some(0), "{branch}: {said}");
    }
    let _ = std::fs::remove_dir_all(&repo);
    let _ = std::fs::remove_file(repo.with_extension("words"));
}
