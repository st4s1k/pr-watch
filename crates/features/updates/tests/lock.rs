use prw_core::statedir::StateDir;
use prw_updates::lock::Lock;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::Duration;

const HOLD_ENV: &str = "PRW_TEST_HOLD_UPDATE_LOCK";
const READY: &str = "PRW_LOCK_HELD";

struct Holder {
    child: Child,
    _stdout: ChildStdout,
}

impl Holder {
    #[allow(clippy::disallowed_methods)]
    fn spawn(state: &StateDir) -> Self {
        let exe = std::env::current_exe().expect("test binary path");
        let mut child = Command::new(exe)
            .args(["--exact", "hold_lock_helper", "--nocapture"])
            .env(HOLD_ENV, state.as_os_str())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn lock holder");
        let stdout = child.stdout.take().expect("piped stdout");
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        loop {
            line.clear();
            let n = reader.read_line(&mut line).expect("read ready line");
            assert!(n > 0, "child exited before taking the lock");
            if line.trim_end() == READY {
                break;
            }
        }
        Self {
            child,
            _stdout: reader.into_inner(),
        }
    }

    fn release(mut self) {
        drop(self.child.stdin.take());
        let status = self.child.wait().expect("wait for child");
        assert!(status.success(), "child exited cleanly: {status}");
    }

    fn kill(mut self) {
        self.child.kill().expect("kill child");
        let _ = self.child.wait().expect("reap killed child");
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn fresh_state(name: &str) -> StateDir {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("updates-lock")
        .join(format!("{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create state dir");
    StateDir::new(dir)
}

#[test]
fn hold_lock_helper() {
    let Ok(dir) = std::env::var(HOLD_ENV) else {
        return;
    };
    let state = StateDir::new(PathBuf::from(dir));
    let _lock = Lock::take(&state).expect("child takes update lock");
    println!("{READY}");
    std::io::stdout().flush().expect("flush stdout");
    let mut buf = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut buf);
}

#[test]
fn two_processes_cannot_hold_the_lock_at_once() {
    let state = fresh_state("two-processes");
    let child = Holder::spawn(&state);
    assert!(Lock::held(&state));
    assert!(Lock::take(&state).is_none());
    child.release();
    assert!(!Lock::held(&state));
    assert!(Lock::take(&state).is_some());
}

#[test]
fn a_held_lock_older_than_thirty_minutes_still_holds() {
    let state = fresh_state("older-than-30m");
    let child = Holder::spawn(&state);
    let file = OpenOptions::new()
        .write(true)
        .open(state.join(".update.lock"))
        .expect("open lock file");
    let old = file
        .metadata()
        .expect("lock metadata")
        .modified()
        .expect("lock mtime")
        - Duration::from_secs(31 * 60);
    file.set_modified(old).expect("backdate lock mtime");
    drop(file);
    assert!(Lock::held(&state));
    assert!(Lock::take(&state).is_none());
    child.release();
}

#[test]
fn a_killed_process_frees_the_lock_at_once() {
    let state = fresh_state("killed-process");
    let child = Holder::spawn(&state);
    assert!(Lock::held(&state));
    child.kill();
    assert!(!Lock::held(&state));
    assert!(Lock::take(&state).is_some());
}

#[test]
fn one_process_takes_the_lock_once_and_again_after_drop() {
    let state = fresh_state("same-process");
    let first = Lock::take(&state);
    assert!(first.is_some());
    assert!(Lock::held(&state));
    assert!(Lock::take(&state).is_none());
    drop(first);
    assert!(!Lock::held(&state));
    assert!(Lock::take(&state).is_some());
}
