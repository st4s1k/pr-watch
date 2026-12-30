use std::io::Cursor;

use prw_action::action::GitCredential as Verb;
use prw_core::githost::MockGitHost;
use prw_core::session::env::clear_agent_session_marks;

use super::GitCredential;

#[test]
fn get_prints_username_and_password_for_a_host_with_a_token() {
    clear_agent_session_marks();
    let mut host = MockGitHost::new();
    host.expect_credential()
        .withf(|name| name == "ghe.example.com")
        .times(1)
        .returning(|_| Some("tok-123".into()));
    let out = GitCredential::new(Some(&host)).run(
        Verb::Get,
        Cursor::new("protocol=https\nhost=ghe.example.com\n\n"),
    );
    assert_eq!(out, "username=x-access-token\npassword=tok-123\n");
}

#[test]
fn get_prints_nothing_without_a_token_or_host() {
    clear_agent_session_marks();
    let mut host = MockGitHost::new();
    host.expect_credential().returning(|_| None);
    let out = GitCredential::new(Some(&host))
        .run(Verb::Get, Cursor::new("protocol=https\nhost=github.com\n"));
    assert_eq!(out, "");

    let no_host = GitCredential::new(Some(&host)).run(Verb::Get, Cursor::new("protocol=https\n"));
    assert_eq!(no_host, "");
}

#[test]
fn get_prints_nothing_unless_protocol_is_https() {
    clear_agent_session_marks();
    let host = MockGitHost::new();
    for input in [
        "protocol=http\nhost=ghe.example.com\n\n",
        "host=ghe.example.com\n\n",
    ] {
        let out = GitCredential::new(Some(&host)).run(Verb::Get, Cursor::new(input));
        assert_eq!(out, "");
    }
}

#[test]
fn store_and_erase_print_nothing_and_do_not_read_keychain() {
    clear_agent_session_marks();
    let host = MockGitHost::new();
    for verb in [Verb::Store, Verb::Erase] {
        let out = GitCredential::new(Some(&host)).run(verb, Cursor::new("host=github.com\n"));
        assert_eq!(out, "");
    }
}

#[test]
fn get_refuses_inside_agent_sessions_without_reading_keychain() {
    let mut host = MockGitHost::new();
    host.expect_credential().times(0);
    let out = GitCredential::new(Some(&host)).run_in(
        Verb::Get,
        Cursor::new("protocol=https\nhost=ghe.example.com\n\n"),
        true,
    );
    assert_eq!(out, "");

    for (bg, kind) in [
        (Some("session-1"), None),
        (None, Some("review")),
        (Some("session-1"), Some("review")),
    ] {
        clear_agent_session_marks();
        if let Some(value) = bg {
            std::env::set_var("PR_WATCH_BACKGROUND", value);
        }
        if let Some(value) = kind {
            std::env::set_var("PRW_SESSION_KIND", value);
        }
        let out = GitCredential::new(Some(&host)).run(
            Verb::Get,
            Cursor::new("protocol=https\nhost=ghe.example.com\n\n"),
        );
        assert_eq!(out, "", "bg={bg:?} kind={kind:?}");
    }
    for (key, value) in [
        ("CLAUDECODE", "1"),
        ("CLAUDE_CODE_ENTRYPOINT", "cli"),
        ("ANTIGRAVITY_CLI_ALIAS", "agy"),
    ] {
        clear_agent_session_marks();
        std::env::set_var(key, value);
        let out = GitCredential::new(Some(&host)).run(
            Verb::Get,
            Cursor::new("protocol=https\nhost=ghe.example.com\n\n"),
        );
        assert_eq!(out, "", "{key}={value}");
    }
    clear_agent_session_marks();
}
