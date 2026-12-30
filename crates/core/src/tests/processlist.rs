use std::io::Read;
use std::process::{Command, Stdio};

use super::*;

#[test]
#[ignore = "the child of the_list_holds_this_process_and_a_child_with_its_parent_and_its_words"]
fn a_child_that_waits() {
    let _ = std::io::stdin().read(&mut [0u8; 1]);
}

#[test]
fn the_list_holds_this_process_and_a_child_with_its_parent_and_its_words() {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "processlist::tests::a_child_that_waits",
            "--exact",
            "--ignored",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let own = std::process::id();

    let all = ProcessList::read();

    child.kill().unwrap();
    child.wait().unwrap();
    let all = all.unwrap();
    assert!(all.has(own), "this process {own}");
    let listed = all.0.iter().find(|one| one.pid == child.id()).unwrap();
    assert_eq!(listed.ppid, own);
    assert!(
        listed.command.ends_with("--exact --ignored"),
        "{}",
        listed.command
    );
    assert_eq!(all.ancestors(child.id()).first(), Some(&own));
    assert!(ProcessList::read_system().unwrap().has(own));
}
