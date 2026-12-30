use std::io::Cursor;

use prw_action::action::GitCredential as Verb;
use prw_core::githost::MockGitHost;
use prw_core::session::env::{clear_agent_session_marks, Process, Processes};

use super::GitCredential;

fn plain_processes() -> Processes {
    Processes(vec![
        Process {
            pid: 10,
            ppid: 1,
            command: "/bin/zsh".into(),
        },
        Process {
            pid: 20,
            ppid: 10,
            command: "/usr/bin/git credential fill".into(),
        },
        Process {
            pid: 30,
            ppid: 20,
            command: "ticket-workflow git-credential get".into(),
        },
    ])
}

#[test]
fn get_prints_username_and_password_for_a_host_with_a_token() {
    clear_agent_session_marks();
    let mut host = MockGitHost::new();
    host.expect_credential()
        .withf(|name| name == "ghe.example.com")
        .times(1)
        .returning(|_| Some("tok-123".into()));
    let out = GitCredential::new(Some(&host)).run_with(
        Verb::Get,
        Cursor::new("protocol=https\nhost=ghe.example.com\n\n"),
        30,
        &plain_processes(),
    );
    assert_eq!(out, "username=x-access-token\npassword=tok-123\n");
}

#[test]
fn get_prints_nothing_without_a_token_or_host() {
    clear_agent_session_marks();
    let processes = plain_processes();
    let mut host = MockGitHost::new();
    host.expect_credential().returning(|_| None);
    let out = GitCredential::new(Some(&host)).run_with(
        Verb::Get,
        Cursor::new("protocol=https\nhost=github.com\n"),
        30,
        &processes,
    );
    assert_eq!(out, "");

    let no_host = GitCredential::new(Some(&host)).run_with(
        Verb::Get,
        Cursor::new("protocol=https\n"),
        30,
        &processes,
    );
    assert_eq!(no_host, "");
}

#[test]
fn get_prints_nothing_unless_protocol_is_https() {
    clear_agent_session_marks();
    let processes = plain_processes();
    let host = MockGitHost::new();
    for input in [
        "protocol=http\nhost=ghe.example.com\n\n",
        "host=ghe.example.com\n\n",
    ] {
        let out =
            GitCredential::new(Some(&host)).run_with(Verb::Get, Cursor::new(input), 30, &processes);
        assert_eq!(out, "");
    }
}

#[test]
fn store_and_erase_print_nothing_and_do_not_read_keychain() {
    clear_agent_session_marks();
    let processes = plain_processes();
    let host = MockGitHost::new();
    for verb in [Verb::Store, Verb::Erase] {
        let out = GitCredential::new(Some(&host)).run_with(
            verb,
            Cursor::new("host=github.com\n"),
            30,
            &processes,
        );
        assert_eq!(out, "");
    }
}

fn unused_host() -> MockGitHost {
    let mut host = MockGitHost::new();
    host.expect_credential().times(0);
    host
}

#[test]
fn get_refuses_inside_agent_sessions_without_reading_keychain() {
    let host = unused_host();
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

#[test]
fn get_refuses_under_agent_or_session_ancestor_without_env_marks() {
    clear_agent_session_marks();
    let host = unused_host();
    for ancestor in [
        "/Users/x/bin/pr-watch-session chat-1 --state-dir /Users/x/.pr-watch --job chat -- claude",
        r#""C:\Program Files\PR Watch\pr-watch-session.exe" chat-1 --state-dir C:\s -- claude"#,
        "/Users/x/.local/bin/claude --permission-mode bypassPermissions",
        "~/.local/share/claude/versions/2.1.358",
        r#"node "C:\Program Files\nodejs\node_modules\@anthropic-ai\claude-code\cli.js""#,
        "nodejs /usr/lib/node_modules/@google/antigravity-cli/index.js",
        "/Users/x/.local/bin/agy -p task",
    ] {
        let processes = Processes(vec![
            Process {
                pid: 10,
                ppid: 1,
                command: ancestor.into(),
            },
            Process {
                pid: 20,
                ppid: 10,
                command: "/usr/bin/git credential fill".into(),
            },
            Process {
                pid: 30,
                ppid: 20,
                command: "ticket-workflow git-credential get".into(),
            },
        ]);
        let out = GitCredential::new(Some(&host)).run_with(
            Verb::Get,
            Cursor::new("protocol=https\nhost=ghe.example.com\n\n"),
            30,
            &processes,
        );
        assert_eq!(out, "", "{ancestor}");
    }
}

#[test]
fn get_refuses_for_double_forked_child_via_session_or_console_peer() {
    clear_agent_session_marks();
    let host = unused_host();
    let orphaned = Processes(vec![
        Process {
            pid: 10,
            ppid: 1,
            command: "/Users/x/bin/pr-watch-session chat-1 --state-dir /s -- claude".into(),
        },
        Process {
            pid: 20,
            ppid: 10,
            command: "/bin/zsh".into(),
        },
        Process {
            pid: 40,
            ppid: 99,
            command: "ticket-workflow git-credential get".into(),
        },
    ]);
    let out = GitCredential::new(Some(&host)).run_for(
        Verb::Get,
        Cursor::new("protocol=https\nhost=ghe.example.com\n\n"),
        40,
        &[20],
        &orphaned,
    );
    assert_eq!(out, "");
}
