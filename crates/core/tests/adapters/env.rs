#![cfg(unix)]

use std::process::Command;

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
