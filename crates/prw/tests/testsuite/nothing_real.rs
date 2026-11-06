//! A test lets nothing real out: the sandbox points the system's opener at a log, finds only the fake claude, and
//! ends every session host the test left, also when the test fails (the maintainer, 2026-10-31: 68 Finder windows,
//! 278 real `claude` processes).
use crate::common::server::Server;
use crate::common::PRW;

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::json;
use testkit::Sandbox;

#[test]
fn an_open_goes_to_the_sandboxs_open_log_not_to_finder() {
    let s = Sandbox::new(PRW);
    let server = Server::start(&s, &[]);
    let said = server.api("POST", "/api/action", &json!({"action": "reveal-logs"}));
    assert_eq!(said.code, 200, "{}", said.body);
    let calls = s.open_calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0]["what"], "open");
}

#[test]
fn the_only_claude_a_sandbox_finds_is_the_fake_one() {
    let s = Sandbox::new(PRW);
    assert!(s
        .bin()
        .join(format!("claude{}", std::env::consts::EXE_SUFFIX))
        .is_file());
    let command = s.command(std::path::Path::new(PRW));
    let places = command
        .get_envs()
        .find(|(name, _)| *name == "PRW_PLACES")
        .and_then(|(_, value)| value)
        .expect("PRW_PLACES is set");
    assert!(
        std::path::Path::new(places).starts_with(s.root()),
        "{places:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_session_host_a_test_left_ends_with_its_sandbox() {
    let pid = {
        let s = Sandbox::new(PRW);
        let tty = s.fake("fake-tty");
        let started = s.prw(&["host", "t1", "--", tty.to_str().unwrap()]);
        assert_eq!(started.code, 0, "{}", started.err);
        let listed = s.prw(&["sessions", "--json"]).json();
        listed["sessions"][0]["pid"].as_u64().expect("a pid")
        // the sandbox drops here, as when a test fails or panics
    };
    let ends = Instant::now() + Duration::from_secs(10);
    while alive(pid) && Instant::now() < ends {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!alive(pid), "pr-watch-session {pid} outlived its test");
}

#[cfg(unix)]
fn alive(pid: u64) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}
