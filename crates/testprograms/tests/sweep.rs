use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};

use testprograms::{sweep, Running};

#[cfg(unix)]
#[test]
fn a_session_host_of_a_dead_sandbox_is_killed_on_sweep() {
    use std::os::unix::process::CommandExt;

    let temp = std::env::temp_dir().join(format!("prw-sweeptest-{}", std::process::id()));
    let state = temp.join("prw-sandbox-4000000000-1/state");
    fs::create_dir_all(&state).unwrap();
    let name = format!(
        "{}/pr-watch-session s1 --state-dir {} --",
        temp.display(),
        state.display()
    );
    let mut host = Command::new("bash")
        .args(["-c", "exec -a \"$0\" sleep 60", &name])
        .process_group(0)
        .spawn()
        .unwrap();
    let ends = Instant::now() + Duration::from_secs(5);
    let started = |pid: u32| {
        Running::read().is_some_and(|all| {
            all.0
                .iter()
                .any(|one| one.pid == pid && one.command.contains("--state-dir"))
        })
    };
    while !started(host.id()) && Instant::now() < ends {
        std::thread::sleep(Duration::from_millis(20));
    }
    sweep(&temp, Running::read);
    let died = (0..250).any(|_| {
        std::thread::sleep(Duration::from_millis(20));
        host.try_wait().unwrap().is_some()
    });
    let _ = host.kill();
    let _ = fs::remove_dir_all(&temp);
    assert!(died, "the host of the dead sandbox was killed");
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("prw-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct HostChild {
    child: Child,
    _stdin: Option<ChildStdin>,
}

impl HostChild {
    fn spawn(host_bin: &Path, id: &str, state_dir: &Path) -> Self {
        let mut child = Command::new(host_bin)
            .args([id, "--state-dir"])
            .arg(state_dir)
            .args(["--job", "fix", "--", "fake"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().unwrap();
        let mut line = String::new();
        BufReader::new(stdout).read_line(&mut line).unwrap();
        assert_eq!(line.trim(), "ready");
        Self {
            child,
            _stdin: stdin,
        }
    }

    fn pid(&self) -> u32 {
        self.child.id()
    }

    fn wait_exit(&mut self, timeout: Duration) -> bool {
        let ends = Instant::now() + timeout;
        while Instant::now() < ends {
            if self.child.try_wait().unwrap().is_some() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    fn is_alive(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
            && Running::read().is_some_and(|all| all.has(self.pid()))
    }
}

impl Drop for HostChild {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn dead_pid() -> u32 {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fake-tty"))
        .arg("-p")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    child.wait().unwrap();
    pid
}

#[test]
fn sweep_kills_orphaned_host_for_dead_sandbox_with_and_without_folder() {
    let temp = TempDir::new("sweep-orphans");
    let bin = temp.0.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let host_bin = bin.join(format!("pr-watch-session{}", std::env::consts::EXE_SUFFIX));
    fs::copy(env!("CARGO_BIN_EXE_fake-tty"), &host_bin).unwrap();

    let dead = dead_pid();
    let dead_with_dir = temp.0.join(format!("prw-sandbox-{dead}-1"));
    let dead_without_dir = temp.0.join(format!("prw-sandbox-{dead}-2"));
    let live_dir = temp.0.join(format!("prw-sandbox-{}-3", std::process::id()));
    fs::create_dir_all(dead_with_dir.join("state")).unwrap();
    fs::create_dir_all(live_dir.join("state")).unwrap();

    let mut host_with_dir = HostChild::spawn(&host_bin, "s1", &dead_with_dir.join("state"));
    let mut host_without_dir = HostChild::spawn(&host_bin, "s2", &dead_without_dir.join("state"));
    let mut live_host = HostChild::spawn(&host_bin, "s3", &live_dir.join("state"));

    let running = Running::read().expect("process list");
    assert!(running.has(host_with_dir.pid()));
    assert!(running.has(host_without_dir.pid()));
    assert!(running.has(live_host.pid()));

    let swept = sweep(&temp.0, Running::read);

    assert_eq!(swept, vec![dead_with_dir.clone()]);
    assert!(!dead_with_dir.exists(), "dead sandbox folder is swept");
    assert!(live_dir.exists(), "live sandbox folder stays");
    assert!(
        host_with_dir.wait_exit(Duration::from_secs(5)),
        "dead sandbox host with folder exits"
    );
    assert!(
        host_without_dir.wait_exit(Duration::from_secs(5)),
        "dead sandbox host without folder exits"
    );
    assert!(live_host.is_alive(), "live sandbox host stays alive");
}
