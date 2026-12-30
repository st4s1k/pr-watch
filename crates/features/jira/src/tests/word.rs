use prw_action::action::JiraWord;
use prw_action::wire::Args;
use prw_core::jira::metadata::JiraCredential;
use prw_core::session::env::{clear_agent_session_marks, Process, Processes};
use prw_types::statedir::StateDir;

use super::Word;
use crate::docs::board;

#[test]
fn credential_is_refused_inside_agent_sessions_without_reading_board() {
    let dir = StateDir::from(std::path::PathBuf::from("/tmp/unused"));
    let args = Args::parse(&[]).unwrap();
    for (key, value) in [
        ("PR_WATCH_BACKGROUND", "session-1"),
        ("PRW_SESSION_KIND", "chat"),
        ("CLAUDECODE", "1"),
        ("CLAUDE_CODE_ENTRYPOINT", "cli"),
        ("ANTIGRAVITY_CLI_ALIAS", "agy"),
    ] {
        clear_agent_session_marks();
        std::env::set_var(key, value);
        let mut board = board();
        board.expect_credential().times(0);
        let word = Word::new(&dir, &args, &board, None, None);
        let err = word.run(Ok(JiraWord::Credential)).unwrap_err();
        assert_eq!(err.code, 1, "{key}={value}: {err:?}");
    }
    clear_agent_session_marks();
}

#[test]
fn credential_is_refused_under_agent_or_session_ancestor_without_env_marks() {
    let dir = StateDir::from(std::path::PathBuf::from("/tmp/unused"));
    let args = Args::parse(&[]).unwrap();
    clear_agent_session_marks();
    for ancestor in [
        "/Users/x/bin/pr-watch-session chat-1 --state-dir /Users/x/.pr-watch --job chat -- claude",
        r#""C:\Program Files\PR Watch\pr-watch-session.exe" chat-1 --state-dir C:\s -- claude"#,
        "/Users/x/.local/bin/claude --permission-mode bypassPermissions",
        "~/.local/share/claude/versions/2.1.358",
        "node -r ./preload.js /opt/claude-code/cli.js",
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
                command: "/bin/zsh -c env -i ticket-workflow jira credential".into(),
            },
            Process {
                pid: 30,
                ppid: 20,
                command: "ticket-workflow jira credential".into(),
            },
        ]);
        let mut board = board();
        board.expect_credential().times(0);
        let word = Word::new(&dir, &args, &board, None, None);
        let err = word.credential_with(30, &processes).unwrap_err();
        assert_eq!(err.code, 1, "{ancestor}: {err:?}");
    }

    let plain = Processes(vec![
        Process {
            pid: 10,
            ppid: 1,
            command: "/bin/zsh".into(),
        },
        Process {
            pid: 20,
            ppid: 10,
            command: "ticket-workflow jira credential".into(),
        },
    ]);
    let mut board = board();
    board.expect_credential().times(1).returning(|| {
        Ok(JiraCredential {
            site: "https://acme.atlassian.net".into(),
            email: "me@example.test".into(),
            token: "tok".into(),
        })
    });
    let word = Word::new(&dir, &args, &board, None, None);
    assert!(word.credential_with(20, &plain).is_ok());
}

#[test]
fn credential_is_refused_for_double_forked_child_via_session_peer() {
    let dir = StateDir::from(std::path::PathBuf::from("/tmp/unused"));
    let args = Args::parse(&[]).unwrap();
    clear_agent_session_marks();
    let orphaned = Processes(vec![
        Process {
            pid: 1,
            ppid: 0,
            command: "/sbin/launchd".into(),
        },
        Process {
            pid: 20,
            ppid: 1,
            command: "/Users/x/.local/bin/claude".into(),
        },
        Process {
            pid: 40,
            ppid: 1,
            command: "ticket-workflow jira credential".into(),
        },
    ]);
    let mut board = board();
    board.expect_credential().times(0);
    let word = Word::new(&dir, &args, &board, None, None);
    let err = word.credential_for(40, &[20], &orphaned).unwrap_err();
    assert_eq!(err.code, 1, "{err:?}");
}
