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
