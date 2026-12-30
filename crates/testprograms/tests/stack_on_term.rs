#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

#[inline(never)]
fn planted_sleep_frame(ready: &mpsc::Sender<()>) {
    let _ = ready.send(());
    std::thread::sleep(Duration::from_secs(30));
    std::hint::black_box(ready);
}

#[test]
#[ignore = "planted timeout target for stack-on-term test and stack-proof"]
fn planted_child() {
    let (tx, rx) = mpsc::channel();
    let _handle = std::thread::Builder::new()
        .name("planted-sleeper".to_string())
        .spawn(move || planted_sleep_frame(&tx))
        .unwrap();
    rx.recv().unwrap();
    println!("READY {}", std::process::id());
    let _ = std::io::stdout().flush();
    std::thread::sleep(Duration::from_secs(30));
}

fn thread_block_count(stderr: &str) -> usize {
    stderr
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            trimmed.starts_with("Thread ")
                || trimmed.starts_with("TID ")
                || trimmed
                    .split_whitespace()
                    .nth(1)
                    .is_some_and(|word| word.starts_with("Thread_"))
        })
        .count()
}

fn stack_tool_installed() -> bool {
    #[cfg(target_os = "linux")]
    {
        let Some(path) = std::env::var_os("PATH") else {
            return false;
        };
        std::env::split_paths(&path)
            .any(|dir| dir.join("gdb").is_file() || dir.join("eu-stack").is_file())
    }
    #[cfg(not(target_os = "linux"))]
    {
        true
    }
}

#[test]
#[ignore = "planted exit target for stack-on-term test"]
fn planted_exit_42() {
    std::process::exit(42);
}

#[test]
#[ignore = "planted grandchild sleeper for stack-on-term test"]
fn planted_sleeper() {
    std::thread::sleep(Duration::from_secs(30));
}

#[test]
#[ignore = "planted process group target for stack-on-term test"]
fn planted_with_grandchild() {
    let current = std::env::current_exe().unwrap();
    let mut grand = Command::new(&current)
        .args(["--exact", "stack_on_term::planted_sleeper", "--ignored"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    println!("READY {} {}", std::process::id(), grand.id());
    let _ = std::io::stdout().flush();
    let _ = grand.wait();
}

#[test]
#[ignore = "planted SIGTERM-ignoring target for stack-on-term test"]
fn planted_ignore_sigterm() {
    let ignored = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, ignored).unwrap();
    println!("READY {}", std::process::id());
    let _ = std::io::stdout().flush();
    std::thread::sleep(Duration::from_secs(30));
}

#[test]
#[ignore = "planted pgid target for stack-on-term test"]
fn planted_print_pgid() {
    let pid = std::process::id();
    let pgid = rustix::process::getpgrp().as_raw_pid();
    println!("PGID {pid} {pgid}");
    let _ = std::io::stdout().flush();
}

#[test]
#[ignore = "planted signal-exit target for stack-on-term test"]
fn planted_self_sigkill() {
    let _ = rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
}

fn function_body<'a>(source: &'a str, name: &str) -> &'a str {
    let needle = format!("fn {name}(");
    let start = source
        .find(&needle)
        .unwrap_or_else(|| panic!("missing `{needle}` in stack-on-term.rs"));
    let rest = &source[start..];
    let open = rest.find('{').expect("function opening brace");
    let mut depth = 0usize;
    for (offset, ch) in rest[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &rest[..=open + offset];
                }
            }
            _ => {}
        }
    }
    panic!("unclosed function `{name}`");
}

#[test]
fn install_term_handler_avoids_unsafe_zeroed_and_forwards_exit_code() {
    let source = include_str!("../src/bin/stack-on-term.rs");
    assert!(
        !source.contains("std::mem::zeroed"),
        "stack-on-term.rs must not use std::mem::zeroed"
    );
    let body = function_body(source, "install_term_handler");
    assert!(
        !body.contains("unsafe {"),
        "install_term_handler must not use unsafe blocks"
    );

    let current = std::env::current_exe().unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_stack-on-term"))
        .arg(&current)
        .args(["--exact", "stack_on_term::planted_exit_42", "--ignored"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap_or_else(|why| panic!("run stack-on-term: {why}"));
    assert_eq!(status.code(), Some(42));
}

#[test]
fn term_signal_uses_signal_hook_consts_and_returns_128_plus_sigterm() {
    let source = include_str!("../src/bin/stack-on-term.rs");
    for forbidden in ["libc::sigaction", "libc::sigemptyset", "extern \"C\""] {
        assert!(
            !source.contains(forbidden),
            "stack-on-term.rs must not contain `{forbidden}`"
        );
    }
    let body = function_body(source, "install_term_handler");
    assert!(
        !body.contains("libc::SIGTERM"),
        "install_term_handler must use signal_hook::consts::SIGTERM, not libc::SIGTERM"
    );
    assert!(
        source.contains("signal_hook::consts::SIGTERM"),
        "stack-on-term.rs must reference signal_hook::consts::SIGTERM"
    );

    let current = std::env::current_exe().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_stack-on-term"));
    cmd.arg(&current)
        .args([
            "--exact",
            "stack_on_term::planted_child",
            "--ignored",
            "--nocapture",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0);
    let mut child = cmd
        .spawn()
        .unwrap_or_else(|why| panic!("spawn stack-on-term: {why}"));
    let wrapper_pgid = i32::try_from(child.id()).unwrap();
    let reader = BufReader::new(child.stdout.take().unwrap());
    for line in reader.lines() {
        if line.unwrap().starts_with("READY ") {
            break;
        }
    }
    let signaled = unsafe { libc::kill(-wrapper_pgid, libc::SIGTERM) };
    assert_eq!(signaled, 0, "kill -SIGTERM -{wrapper_pgid} failed");
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(128 + libc::SIGTERM));
}

fn wait_for_esrch(
    mut probe: impl FnMut() -> Result<(), Option<i32>>,
    timeout: Duration,
) -> Result<(), String> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match probe() {
            Err(Some(code)) if code == libc::ESRCH => return Ok(()),
            Err(other) => return Err(format!("unexpected errno {other:?}")),
            Ok(()) if std::time::Instant::now() >= deadline => {
                return Err("process still alive past deadline".to_string());
            }
            Ok(()) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}

fn wait_until_gone(pid: i32) {
    let result = wait_for_esrch(
        || {
            if unsafe { libc::kill(pid, 0) } == 0 {
                Ok(())
            } else {
                Err(std::io::Error::last_os_error().raw_os_error())
            }
        },
        Duration::from_secs(2),
    );
    assert!(
        result.is_ok(),
        "pid {pid} still alive after wrapper exit: {}",
        result.unwrap_err()
    );
}

#[test]
fn wait_for_esrch_polls_until_process_is_reaped() {
    let mut attempts = 0usize;
    let res = wait_for_esrch(
        || {
            attempts += 1;
            if attempts < 3 {
                Ok(())
            } else {
                Err(Some(libc::ESRCH))
            }
        },
        Duration::from_secs(1),
    );
    assert_eq!(res, Ok(()));
    assert_eq!(attempts, 3);

    let timed_out = wait_for_esrch(|| Ok(()), Duration::from_millis(20));
    assert!(timed_out.is_err());
}

#[test]
fn terminate_child_sends_sigterm_to_process_group_without_unsafe() {
    let source = include_str!("../src/bin/stack-on-term.rs");
    let body = function_body(source, "terminate_child");
    assert!(
        !body.contains("libc::SIGTERM"),
        "terminate_child must not send SIGTERM through unsafe libc::kill"
    );

    let current = std::env::current_exe().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_stack-on-term"));
    cmd.arg(&current)
        .args([
            "--exact",
            "stack_on_term::planted_with_grandchild",
            "--ignored",
            "--nocapture",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0);
    let mut child = cmd
        .spawn()
        .unwrap_or_else(|why| panic!("spawn stack-on-term: {why}"));
    let wrapper_pgid = i32::try_from(child.id()).unwrap();
    let reader = BufReader::new(child.stdout.take().unwrap());
    let mut pids: Option<(i32, i32)> = None;
    for line in reader.lines() {
        let line = line.unwrap();
        if let Some(rest) = line.strip_prefix("READY ") {
            let mut parts = rest.split_whitespace();
            let first = parts.next().unwrap().parse().unwrap();
            let second = parts.next().unwrap().parse().unwrap();
            pids = Some((first, second));
            break;
        }
    }
    let (child_pid, grand_pid) = pids.expect("planted process group printed READY <pid> <grand>");
    let signaled = unsafe { libc::kill(-wrapper_pgid, libc::SIGTERM) };
    assert_eq!(signaled, 0, "kill -SIGTERM -{wrapper_pgid} failed");
    let status = child.wait().unwrap();
    assert!(!status.success(), "expected non-zero exit, got {status}");

    let alive = unsafe { libc::kill(child_pid, 0) };
    assert_eq!(alive, -1, "pid {child_pid} still alive after wrapper exit");
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
    wait_until_gone(grand_pid);
}

#[test]
fn terminate_child_waits_for_sigterm_exit_without_unsafe_wnohang() {
    let source = include_str!("../src/bin/stack-on-term.rs");
    let body = function_body(source, "terminate_child");
    assert!(
        !body.contains("libc::WNOHANG"),
        "terminate_child must not poll child exit with unsafe WNOHANG waitpid"
    );

    let current = std::env::current_exe().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_stack-on-term"));
    cmd.arg(&current)
        .args([
            "--exact",
            "stack_on_term::planted_child",
            "--ignored",
            "--nocapture",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0);
    let mut child = cmd
        .spawn()
        .unwrap_or_else(|why| panic!("spawn stack-on-term: {why}"));
    let wrapper_pgid = i32::try_from(child.id()).unwrap();
    let reader = BufReader::new(child.stdout.take().unwrap());
    let mut child_pid: Option<i32> = None;
    for line in reader.lines() {
        let line = line.unwrap();
        if let Some(rest) = line.strip_prefix("READY ") {
            child_pid = Some(rest.trim().parse().unwrap());
            break;
        }
    }
    let child_pid = child_pid.expect("planted child printed READY <pid>");
    let signaled = unsafe { libc::kill(-wrapper_pgid, libc::SIGTERM) };
    assert_eq!(signaled, 0, "kill -SIGTERM -{wrapper_pgid} failed");
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(128 + libc::SIGTERM));
    let alive = unsafe { libc::kill(child_pid, 0) };
    assert_eq!(alive, -1, "child pid {child_pid} still alive");
}

#[test]
fn terminate_child_escalates_to_sigkill_without_unsafe() {
    let source = include_str!("../src/bin/stack-on-term.rs");
    let body = function_body(source, "terminate_child");
    assert!(
        !body.contains("unsafe {"),
        "terminate_child must not contain any unsafe block"
    );

    let current = std::env::current_exe().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_stack-on-term"));
    cmd.arg(&current)
        .args([
            "--exact",
            "stack_on_term::planted_ignore_sigterm",
            "--ignored",
            "--nocapture",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0);
    let mut child = cmd
        .spawn()
        .unwrap_or_else(|why| panic!("spawn stack-on-term: {why}"));
    let wrapper_pgid = i32::try_from(child.id()).unwrap();
    let reader = BufReader::new(child.stdout.take().unwrap());
    let mut child_pid: Option<i32> = None;
    for line in reader.lines() {
        let line = line.unwrap();
        if let Some(rest) = line.strip_prefix("READY ") {
            child_pid = Some(rest.trim().parse().unwrap());
            break;
        }
    }
    let child_pid = child_pid.expect("planted SIGTERM-ignoring child printed READY <pid>");
    let signaled = unsafe { libc::kill(-wrapper_pgid, libc::SIGTERM) };
    assert_eq!(signaled, 0, "kill -SIGTERM -{wrapper_pgid} failed");
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(128 + libc::SIGTERM));
    let alive = unsafe { libc::kill(child_pid, 0) };
    assert_eq!(
        alive, -1,
        "SIGTERM-ignoring child pid {child_pid} still alive after SIGKILL escalation"
    );
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
}

#[test]
fn spawn_child_starts_own_process_group_without_unsafe_pre_exec() {
    let source = include_str!("../src/bin/stack-on-term.rs");
    assert!(
        !source.contains("pre_exec"),
        "stack-on-term.rs must not use unsafe CommandExt::pre_exec"
    );
    let body = function_body(source, "spawn_child");
    assert!(
        !body.contains("unsafe {"),
        "spawn_child must not contain any unsafe block"
    );
    assert!(
        !body.contains("match env::current_exe()"),
        "spawn_child must use if let Ok(self_exe) = env::current_exe() to satisfy clippy::single_match_else"
    );

    let current = std::env::current_exe().unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_stack-on-term"))
        .arg(&current)
        .args([
            "--exact",
            "stack_on_term::planted_print_pgid",
            "--ignored",
            "--nocapture",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap_or_else(|why| panic!("spawn stack-on-term: {why}"));
    let wrapper_pid = i32::try_from(child.id()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .find_map(|line| line.strip_prefix("PGID "))
        .unwrap_or_else(|| panic!("expected PGID line in stdout:\n{stdout}"));
    let mut parts = line.split_whitespace();
    let child_pid: i32 = parts.next().unwrap().parse().unwrap();
    let child_pgid: i32 = parts.next().unwrap().parse().unwrap();
    assert_eq!(
        child_pgid, child_pid,
        "child must lead its own process group"
    );
    assert_ne!(
        child_pgid, wrapper_pid,
        "child process group must differ from wrapper pid"
    );
}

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
fn stack_on_term_has_no_unsafe_code_and_forwards_child_signal_exit_code() {
    let source = include_str!("../src/bin/stack-on-term.rs");
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "stack-on-term.rs must have no unsafe blocks or functions, found: {hits:?}"
    );
    assert!(
        source.contains("#![forbid(unsafe_code)]"),
        "stack-on-term.rs must forbid unsafe_code"
    );

    let current = std::env::current_exe().unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_stack-on-term"))
        .arg(&current)
        .args([
            "--exact",
            "stack_on_term::planted_self_sigkill",
            "--ignored",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap_or_else(|why| panic!("run stack-on-term: {why}"));
    assert_eq!(status.code(), Some(128 + libc::SIGKILL));
}

#[test]
fn wrapper_writes_all_thread_stacks_and_ends_child_on_sigterm() {
    let current = std::env::current_exe().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_stack-on-term"));
    cmd.arg(&current)
        .args([
            "--exact",
            "stack_on_term::planted_child",
            "--ignored",
            "--nocapture",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    unsafe {
        cmd.pre_exec(|| {
            if libc::setpgid(0, 0) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = cmd
        .spawn()
        .unwrap_or_else(|why| panic!("spawn stack-on-term: {why}"));
    let wrapper_pgid = i32::try_from(child.id()).unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let reader = BufReader::new(stdout);
    let mut child_pid: Option<i32> = None;
    for line in reader.lines() {
        let line = line.unwrap();
        if let Some(rest) = line.strip_prefix("READY ") {
            child_pid = Some(rest.trim().parse().unwrap());
            break;
        }
    }
    let child_pid = child_pid.expect("planted child printed READY <pid>");
    let signaled = unsafe { libc::kill(-wrapper_pgid, libc::SIGTERM) };
    assert_eq!(signaled, 0, "kill -SIGTERM -{wrapper_pgid} failed");

    let mut err_text = String::new();
    stderr.read_to_string(&mut err_text).unwrap();
    let status = child.wait().unwrap();

    assert!(!status.success(), "expected non-zero exit, got {status}");
    if stack_tool_installed() {
        assert!(
            err_text.contains("planted_sleep_frame"),
            "stderr lacked planted_sleep_frame:\n{err_text}"
        );
        let threads = thread_block_count(&err_text);
        assert!(
            threads > 1,
            "expected >1 thread block, got {threads}:\n{err_text}"
        );
    } else {
        assert!(
            err_text.contains("stack-on-term: pid ")
                && err_text.contains("gdb and eu-stack unavailable"),
            "stderr lacked unavailable stack notice:\n{err_text}"
        );
    }
    let alive = unsafe { libc::kill(child_pid, 0) };
    assert_eq!(
        alive, -1,
        "child pid {child_pid} still alive after wrapper exit"
    );
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
}
