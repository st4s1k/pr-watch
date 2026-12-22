#![cfg(unix)]

use std::process::Command;

use prw_core::cli::claude::Claude;
use prw_core::cli::cliprovider::CliProvider;
use prw_core::session::env;

#[test]
fn a_claude_command_starts_with_chrome_integration_off() {
    let s = testkit::Sandbox::answering(&serde_json::json!([]));
    s.install("fake-claude", "claude");

    let command = env::claude_command().expect("a claude on the path");

    assert_eq!(set_to(&command, "CLAUDE_CODE_ENABLE_CFC"), Some("0".into()));
}

#[test]
fn quiet_turns_chrome_integration_off_on_a_plain_command() {
    let mut command = Command::new("claude");

    env::quiet(&mut command);

    assert_eq!(set_to(&command, "CLAUDE_CODE_ENABLE_CFC"), Some("0".into()));
}

fn set_to(command: &Command, name: &str) -> Option<std::ffi::OsString> {
    command
        .get_envs()
        .find(|(one, _)| *one == name)
        .and_then(|(_, value)| value.map(Into::into))
}

#[test]
fn the_login_check_starts_claude_with_telemetry_off() {
    let s = testkit::Sandbox::answering(&serde_json::json!([]));
    s.install("fake-tty", "claude");
    let state = prw_types::statedir::StateDir::new(s.root());

    Claude.login_status(&state);

    let text = std::fs::read_to_string(s.home().join("claude-starts.jsonl")).unwrap();
    let starts: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("a start line"))
        .collect();
    assert_eq!(starts.len(), 1, "{starts:?}");
    testkit::assert_quiet_start(&starts[0]);
}
