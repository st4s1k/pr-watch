#[cfg(unix)]
use std::io::{BufRead, BufReader};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
#[cfg(unix)]
use std::process::{Child, Command, Stdio};
#[cfg(unix)]
use std::time::{Duration, Instant};

use testprograms::ProcessGroup;

fn has_unsafe_token(line: &str) -> bool {
    let mut rest = line;
    while let Some(pos) = rest.find("unsafe") {
        let before_ok = pos == 0
            || !rest.as_bytes()[pos - 1].is_ascii_alphanumeric()
                && rest.as_bytes()[pos - 1] != b'_';
        let after = &rest[pos + "unsafe".len()..];
        let after_ok = after
            .as_bytes()
            .first()
            .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_');
        if before_ok && after_ok {
            let trimmed_after = after.trim_start();
            if trimmed_after.starts_with('{')
                || trimmed_after.starts_with("fn ")
                || trimmed_after.starts_with("impl ")
                || trimmed_after.starts_with("trait ")
            {
                return true;
            }
        }
        rest = after;
    }
    false
}

#[test]
fn processgroup_uses_safe_getpid_and_ignores_own_pid() {
    let source = include_str!("../src/processgroup.rs");
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("getpid") && has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "processgroup.rs must not call unsafe getpid, found: {hits:?}"
    );
    assert!(
        !source.contains("libc::getpid"),
        "processgroup.rs must not call libc::getpid"
    );
    assert!(
        source.contains("self.targets_other(std::process::id())"),
        "windows kill must ignore pid 0, 1, and own pid before taskkill"
    );
    let own = std::process::id();
    assert!(!ProcessGroup(0).targets_other(own));
    assert!(!ProcessGroup(1).targets_other(own));
    assert!(!ProcessGroup(own).targets_other(own));
    assert!(ProcessGroup(own.wrapping_add(1).max(2)).targets_other(own));
    ProcessGroup(0).kill();
    ProcessGroup(1).kill();
    ProcessGroup(own).kill();
}

#[cfg(unix)]
fn wait_exit(child: &mut Child, timeout: Duration) -> bool {
    let ends = Instant::now() + timeout;
    while Instant::now() < ends {
        if child.try_wait().unwrap().is_some() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn processgroup_uses_safe_getpgrp_and_does_not_kill_own_group() {
    let source = include_str!("../src/processgroup.rs");
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("getpgrp") && has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "processgroup.rs must not call unsafe getpgrp, found: {hits:?}"
    );
    assert!(
        !source.contains("libc::getpgrp"),
        "processgroup.rs must not call libc::getpgrp"
    );
    #[cfg(unix)]
    {
        let mut child = Command::new("sleep")
            .arg("60")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        ProcessGroup(pid).kill();
        let exited = wait_exit(&mut child, Duration::from_secs(5));
        let _ = child.kill();
        let _ = child.wait();
        assert!(exited, "child in own group was killed without killing test");
    }
}

#[test]
fn processgroup_uses_safe_kill_process_group_for_child_group() {
    let source = include_str!("../src/processgroup.rs");
    assert!(
        !source.contains("libc::kill(-"),
        "processgroup.rs must not kill process groups through unsafe libc::kill"
    );
    #[cfg(unix)]
    {
        use rustix::io::Errno;
        use rustix::process::{kill_process, test_kill_process, Pid, RawPid, Signal};

        let mut leader = Command::new("sh")
            .args(["-c", "sleep 60 & echo $!; wait"])
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdout = leader.stdout.take().unwrap();
        let mut line = String::new();
        BufReader::new(stdout).read_line(&mut line).unwrap();
        let grandchild_raw: RawPid = line.trim().parse().expect("grandchild pid");
        let grandchild_pid = Pid::from_raw(grandchild_raw).expect("valid grandchild pid");

        ProcessGroup(leader.id()).kill();
        let leader_exited = wait_exit(&mut leader, Duration::from_secs(5));
        let ends = Instant::now() + Duration::from_secs(5);
        let mut grandchild_dead = false;
        while Instant::now() < ends {
            if matches!(test_kill_process(grandchild_pid), Err(Errno::SRCH)) {
                grandchild_dead = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = kill_process(grandchild_pid, Signal::KILL);
        let _ = leader.kill();
        let _ = leader.wait();
        assert!(leader_exited, "process group leader was killed");
        assert!(grandchild_dead, "grandchild in process group was killed");
    }
}

#[test]
fn processgroup_has_no_unsafe_code_and_forbids_unsafe() {
    let source = include_str!("../src/processgroup.rs");
    assert!(
        !source.contains("libc::kill"),
        "processgroup.rs must not call libc::kill"
    );
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "processgroup.rs must have no unsafe blocks or functions, found: {hits:?}"
    );
    assert!(
        source.contains("#![forbid(unsafe_code)]"),
        "processgroup.rs must forbid unsafe_code"
    );
    #[cfg(unix)]
    {
        let mut child = Command::new("sleep")
            .arg("60")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        ProcessGroup(child.id()).kill();
        let exited = wait_exit(&mut child, Duration::from_secs(5));
        let _ = child.kill();
        let _ = child.wait();
        assert!(exited, "standalone child process was killed");
    }
}
