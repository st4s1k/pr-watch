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
    ProcessGroup(0).kill();
    ProcessGroup(1).kill();
    ProcessGroup(std::process::id()).kill();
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
