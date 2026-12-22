use std::io::Read;
use std::process::{Command, Stdio};

use testprograms::processes;

#[test]
#[ignore = "child process helper for sweep::processes test"]
fn holds_stdin_open() {
    let mut buf = [0u8; 1];
    let _ = std::io::stdin().read(&mut buf);
}

#[test]
fn processes_lists_the_own_process_and_a_child_by_its_parent() {
    let exe = std::env::current_exe().expect("test binary");
    let mut child = Command::new(exe)
        .args(["sweep::holds_stdin_open", "--exact", "--ignored"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawns child");
    let own = std::process::id();
    let child_pid = child.id();

    let all = processes().expect("process list");

    let _ = child.kill();
    let _ = child.wait();

    assert!(
        all.iter().any(|one| one.pid == own),
        "own process {own} is listed"
    );
    assert!(
        all.iter()
            .any(|one| one.pid == child_pid && one.ppid == own),
        "child {child_pid} is listed with parent {own}"
    );
}
