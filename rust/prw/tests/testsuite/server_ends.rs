//! The sandbox's `prw serve` ends with its test: when it passes and when it panics.
use crate::common;

use common::server::Server;
use common::PRW;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::process::Command;
use testkit::Sandbox;

fn alive(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[test]
fn a_server_is_gone_when_its_test_ends() {
    let s = Sandbox::new(PRW);
    let server = Server::start(&s, &[]);
    let pid = server.child.id();
    assert!(alive(pid));
    drop(server);
    assert!(!alive(pid), "the server of a passing test still runs");
}

#[test]
fn a_server_is_gone_when_its_test_panics() {
    let s = Sandbox::new(PRW);
    let mut pid = 0;
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let server = Server::start(&s, &[]);
        pid = server.child.id();
        panic!("a failed test");
    }));
    assert!(
        pid != 0 && !alive(pid),
        "the server of a failed test still runs"
    );
}
