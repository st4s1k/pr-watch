use std::fs;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use testkit::{sibling_bin, Running, Sandbox};

struct ChildGuard(Child);

impl ChildGuard {
    fn wait_exit(&mut self, timeout: Duration) -> bool {
        let ends = Instant::now() + timeout;
        while Instant::now() < ends {
            if self.0.try_wait().unwrap().is_some() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_sandbox_never_takes_a_folder_that_a_dead_process_of_the_same_id_left() {
    let first = Sandbox::new("");
    let name = first.root().file_name().unwrap().to_str().unwrap();
    let (stem, count) = name.rsplit_once('-').unwrap();
    let next: usize = count.parse::<usize>().unwrap() + 1;
    let left = first.root().with_file_name(format!("{stem}-{next}"));
    fs::create_dir_all(left.join("bin")).unwrap();
    fs::write(left.join("bin").join("held.txt"), "held").unwrap();

    let second = Sandbox::new("");

    let kept = fs::read_to_string(left.join("bin").join("held.txt"));
    let taken = second.root() == left;
    drop(second);
    let _ = fs::remove_dir_all(&left);
    assert!(!taken, "the folder of the dead process");
    assert_eq!(kept.unwrap(), "held");
}

#[test]
fn sandbox_drop_kills_orphaned_host_without_sock_or_prw() {
    let s = Sandbox::new("");
    let state = s.state();
    let fake_tty = s.fake("fake-tty");
    let host_bin = sibling_bin(&fake_tty, "prw-host", "pr-watch-session");

    let mut host = ChildGuard(
        Command::new(&host_bin)
            .args(["orphan-1", "--state-dir"])
            .arg(&state)
            .args(["--job", "fix", "--"])
            .arg(&fake_tty)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let host_pid = host.0.id();

    let sessions = state.join("sessions");
    let meta = sessions.join("orphan-1.meta.json");
    let ends = Instant::now() + Duration::from_secs(10);
    while !meta.exists() && Instant::now() < ends {
        assert!(
            host.0.try_wait().unwrap().is_none(),
            "host exited before writing meta"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(meta.exists(), "host wrote meta.json");

    let meta_json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&meta).unwrap()).unwrap();
    let child_pid = meta_json["pid"]
        .as_u64()
        .and_then(|pid| u32::try_from(pid).ok());

    for entry in fs::read_dir(&sessions).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().ends_with(".sock") {
            let _ = fs::remove_file(entry.path());
        }
    }
    assert!(!s.may_hold_sessions(), "no sock files remain");

    drop(s);

    assert!(
        host.wait_exit(Duration::from_secs(5)),
        "orphaned host exits when sandbox drops"
    );
    if let Some(pid) = child_pid {
        let wait_child = Instant::now() + Duration::from_secs(3);
        while Running::read().is_some_and(|all| all.has(pid)) && Instant::now() < wait_child {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            !Running::read().is_some_and(|all| all.has(pid)),
            "orphaned host child {pid} exited"
        );
    }
    assert!(
        !Running::read().is_some_and(|all| all.has(host_pid)),
        "orphaned host {host_pid} is gone"
    );
}
