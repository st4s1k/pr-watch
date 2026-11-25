// The pre-push hook (githooks.rs), run for real with a made-up ship lock: a push to main waits for a live holder and says
// so once; the holder's own push, a push to another branch and a dead holder's lock pass.
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn home() -> PathBuf {
    let dir =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("pre-push-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A lock held by `pid` doing `note`
fn lock_for(pid: u32, note: &str, n: u32) -> PathBuf {
    let lock = home().join(format!("lock-{n}"));
    let _ = std::fs::remove_dir_all(&lock);
    std::fs::create_dir_all(&lock).unwrap();
    std::fs::write(lock.join("pid"), pid.to_string()).unwrap();
    std::fs::write(lock.join("for"), note).unwrap();
    lock
}

fn hook(lock: &PathBuf, reference: &str) -> Child {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dev-git-hook"))
        .arg0("pre-push")
        .env("SHIP_LOCK", lock)
        .env("SHIP_LOCK_LOOK", "0.2")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    writeln!(
        child.stdin.take().unwrap(),
        "refs/heads/x abc {reference} def"
    )
    .unwrap();
    child
}

/// The hook's exit code, or None when it still ran after `secs` (it is then stopped)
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
    assert_eq!(
        said,
        "Push to main waits for the second Refactor runner's release v1.306.0\n"
    );
}

#[test]
fn the_holders_own_push_passes_at_once_so_does_a_push_to_another_branch() {
    let mut other = sleeper();
    let mine = lock_for(std::process::id(), "the runner: release v1", 2); // this test is its ancestor
    assert_eq!(code_within(hook(&mine, "refs/heads/main"), 5.0).0, Some(0));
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
