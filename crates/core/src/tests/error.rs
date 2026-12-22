use crate::process::Failed;
use crate::session::{ClientError, EnvError, StartError};
use crate::{
    ClaudeError, ConfigError, GitError, HereError, HostError, OpenError, PlanError, ProgramsError,
    TableError, TurnError,
};
use prw_types::statedir::StateDirError;
use prw_types::SettingsError;

#[test]
fn errors_keep_their_words() {
    assert_eq!(HostError::NoProgram.to_string(), "GitHub is not configured");
    assert_eq!(
        HostError::TimedOut.to_string(),
        "GitHub did not answer in time"
    );
    let json = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
    let words = json.to_string();
    let garbled = HostError::Garbled {
        what: "GitHub's reviews".into(),
        why: json,
    };
    assert_eq!(garbled.to_string(), format!("GitHub's reviews: {words}"));
    assert_eq!(
        HostError::NotJson.to_string(),
        "GitHub's answer is not JSON"
    );
    let gone = || std::io::Error::other("it is gone");
    assert!(EnvError::from(getrandom::Error::UNSUPPORTED)
        .to_string()
        .starts_with("no random bytes: "));
    assert_eq!(TurnError::Said("it said".into()).to_string(), "it said");
    assert_eq!(GitError::Git("git said".into()).to_string(), "git said");
    assert_eq!(
        GitError::NoGit.to_string(),
        "git is not installed: PR Watch pushes through it"
    );
    assert_eq!(
        EnvError::NoClaude.to_string(),
        "claude is not installed: PR Watch's sessions run it"
    );
    assert_eq!(
        StateDirError::FlagWithoutFolder.to_string(),
        "--state-dir needs a folder"
    );
    assert_eq!(
        StateDirError::NoHome.to_string(),
        "the home folder is not known: set PRW_STATE_DIR or pass --state-dir"
    );
    assert_eq!(
        ClientError::NotRunning("s1".into()).to_string(),
        "no session s1 is running"
    );
    assert_eq!(
        ClientError::Session {
            id: "s1".into(),
            why: gone(),
        }
        .to_string(),
        "session s1: it is gone"
    );
}

#[test]
fn the_other_errors_keep_their_words() {
    let io = || std::io::Error::other("it is gone");
    let json = || serde_json::from_str::<serde_json::Value>("{").unwrap_err();
    let json_words = json().to_string();
    let table = |t: &str| t.to_string();
    let said: Vec<(Box<dyn std::error::Error>, String)> = vec![
        (
            GitError::GitNotRun(io()).into(),
            "git cannot run: it is gone".into(),
        ),
        (
            TurnError::NoClaudeCode.into(),
            "Claude Code was not found".into(),
        ),
        (
            EnvError::NoUserHome.into(),
            "the home folder is not known".into(),
        ),
        (
            ClaudeError::NotSettings("/s".into()).into(),
            "/s is not a settings object".into(),
        ),
        (
            ClaudeError::NotValidJson {
                path: "/s".into(),
                why: json(),
            }
            .into(),
            format!("/s is not valid JSON ({json_words})"),
        ),
        (
            ClaudeError::Unreadable {
                path: "/s".into(),
                why: io(),
            }
            .into(),
            "/s is not valid JSON (it is gone)".into(),
        ),
        (
            ClaudeError::BackupNotKept(io()).into(),
            "the backup is not kept: it is gone".into(),
        ),
        (
            ClaudeError::NotWritten {
                path: "/s".into(),
                why: io(),
            }
            .into(),
            "/s is not written: it is gone".into(),
        ),
        (
            EnvError::CannotWrite {
                path: "/s".into(),
                why: io(),
            }
            .into(),
            "/s cannot be written: it is gone".into(),
        ),
        (
            EnvError::NotRead {
                path: "/s".into(),
                why: "half".into(),
            }
            .into(),
            "/s cannot be read, so it is left as it is: half".into(),
        ),
        (ConfigError::NoSetting.into(), "which setting?".into()),
        (
            ConfigError::NotSaved {
                path: "/s".into(),
                why: io(),
            }
            .into(),
            "/s is not saved: it is gone".into(),
        ),
        (
            ConfigError::NotRead {
                path: "/s".into(),
                why: "half".into(),
            }
            .into(),
            "/s cannot be read, so nothing is saved: half".into(),
        ),
        (
            OpenError::OpenerNotStarted(io()).into(),
            "the system's opener did not start: it is gone".into(),
        ),
        (
            OpenError::OpenerFailed("/o".into()).into(),
            "the system's opener failed for /o".into(),
        ),
        (
            OpenError::TimedOut("/o".into()).into(),
            "the system's opener was stopped: its check ran past its limit for /o".into(),
        ),
        (
            OpenError::NotBack.into(),
            "PR Watch did not come back, not even as a new instance".into(),
        ),
        (
            OpenError::LockUnread("app lock open failed: it is gone".into()).into(),
            "cannot tell whether PR Watch came back: app lock open failed: it is gone".into(),
        ),
        (
            HereError::NoOwnPlace(io()).into(),
            "prw's own place is not known: it is gone".into(),
        ),
        (
            HereError::NoApp.into(),
            "this copy has a VERSION file but is in no .app: it cannot swap itself".into(),
        ),
        (
            HereError::NotHere.into(),
            "this copy is neither the app nor a git checkout: it does not update itself".into(),
        ),
        (
            HereError::NoUpstream.into(),
            "the current branch has no upstream; set update_branch (e.g. main)".into(),
        ),
        (
            HereError::ProgramUnread {
                folder: "/o".into(),
                why: io(),
            }
            .into(),
            "the app's program folder /o is not read: it is gone".into(),
        ),
        (
            HereError::NotOneProgram {
                folder: "/o".into(),
                files: 2,
            }
            .into(),
            "the app's program folder /o holds 2 files, not one".into(),
        ),
        (
            SettingsError::NoFolder {
                name: "o/r".into(),
                short: "r".into(),
            }
            .into(),
            "no folder of yours for o/r: none at ~/Workspace/r, and none set in the repo's card in Settings › Repos & rules".into(),
        ),
        (
            SettingsError::FolderGone {
                name: "o/r".into(),
                folder: "/f".into(),
            }
            .into(),
            "your folder of o/r, /f, is gone: set another in the repo's card in Settings › Repos & rules".into(),
        ),
        (
            TurnError::TurnTimedOut("the turn".into()).into(),
            "the turn went past its time limit".into(),
        ),
        (
            TableError::RowNamesNoState {
                table: table("t"),
                event: table("e"),
                id: table("x"),
            }
            .into(),
            "t: row 'e' names x, no state".into(),
        ),
        (
            TableError::Unreached {
                table: table("t"),
                state: table("s"),
            }
            .into(),
            "t: s is never reached".into(),
        ),
        (
            TableError::NoWayOut {
                table: table("t"),
                state: table("s"),
            }
            .into(),
            "t: s is not an end and has no way out".into(),
        ),
        (
            TableError::SharedId(table("t")).into(),
            "t: two states share an id".into(),
        ),
        (
            TableError::NoSender {
                table: table("t"),
                link: table("l"),
            }
            .into(),
            "t: l has no sender".into(),
        ),
        (
            TableError::NoLinkEvent {
                table: table("t"),
                event: table("e"),
            }
            .into(),
            "t: e is no link's event".into(),
        ),
        (
            TableError::NoMover {
                table: table("t"),
                state: table("s"),
            }
            .into(),
            "t: s is not an end and names no mover".into(),
        ),
        (
            TableError::EndHasMover {
                table: table("t"),
                state: table("s"),
            }
            .into(),
            "t: s is an end and names a mover".into(),
        ),
        (
            TableError::OwnerMismatch {
                table: table("t"),
                state: table("s"),
            }
            .into(),
            "t: s's owner disagrees with its mover".into(),
        ),
        (
            TableError::MoverNamesNoState {
                table: table("t"),
                state: table("s"),
                to: table("gone"),
            }
            .into(),
            "t: s's mover names gone, no state".into(),
        ),
        (PlanError::NoNetwork.into(), "no network".into()),
        (PlanError::Http(503).into(), "HTTP 503".into()),
        (PlanError::AnswerChanged.into(), "the answer changed".into()),
        (
            PlanError::NotLoggedIn.into(),
            "not logged in to Claude Code".into(),
        ),
        (
            ProgramsError::NoInstaller("https://x".into()).into(),
            "no installer here: download it from https://x".into(),
        ),
        (
            ProgramsError::InstallerTimedOut.into(),
            "the installer did not end in time".into(),
        ),
        (
            StartError::NoCommand.into(),
            "ticket-workflow host needs a command after --".into(),
        ),
        (
            StartError::AlreadyRunning("s1".into()).into(),
            "session s1 is running".into(),
        ),
        (
            StartError::SocketPathTooLong {
                path: "/s/sessions/a.sock".into(),
                len: 19,
                max: 10,
            }
            .into(),
            "the session socket path is too long: /s/sessions/a.sock is 19 bytes, the limit is 10".into(),
        ),
        (
            StartError::HostNotStarted(io()).into(),
            "the host does not start: it is gone".into(),
        ),
        (
            StartError::EndedAtOnce("exit 1".into()).into(),
            "the session's program ended at once: exit 1".into(),
        ),
        (
            StartError::HostEndedAtOnce("exit 1".into()).into(),
            "the host ended at once (exit 1) and kept no word on why".into(),
        ),
        (
            StartError::HostSilent(std::time::Duration::from_secs(5)).into(),
            "the host did not answer within 5s".into(),
        ),
        (
            StartError::HostMissing("prw-host".into()).into(),
            "prw-host is not next to prw".into(),
        ),
        (
            ClientError::BadAnswer {
                id: "s1".into(),
                why: json(),
            }
            .into(),
            format!("session s1: {json_words}"),
        ),
        (
            ClientError::NotAHost("s1".into()).into(),
            "session s1 does not answer as a host".into(),
        ),
        (
            ClientError::NoAnswer("s1".into()).into(),
            "session s1 closed without an answer".into(),
        ),
        (
            ClientError::NotTakingInput("s1".into()).into(),
            "session s1 does not take input now".into(),
        ),
    ];
    for (error, words) in said {
        assert_eq!(error.to_string(), words);
    }
}

#[test]
fn gh_answers_are_sorted() {
    let sorted = |line: &str| HostError::from_failed(Failed::Said(line.into()));
    assert!(matches!(
        HostError::from_failed(Failed::TimedOut),
        HostError::TimedOut
    ));
    assert!(matches!(sorted("Not Found (HTTP 404)"), HostError::Gone(_)));
    let line = "GraphQL: Could not resolve to a node with the global id of 'x'";
    assert!(matches!(sorted(line), HostError::NoNode(_)));
    assert_eq!(sorted(line).to_string(), line);
    assert!(matches!(
        sorted("Not Modified (HTTP 304)"),
        HostError::NotModified(_)
    ));
    assert!(matches!(sorted("HTTP 500"), HostError::Said(_)));
    assert_eq!(sorted("HTTP 500").to_string(), "HTTP 500");
}

#[test]
fn digits_in_the_words_never_make_a_kind() {
    let sorted = |line: &str| HostError::from_line(line.into());
    let refused = "Resource acme/orders#404 is locked (HTTP 403)";
    assert!(matches!(sorted(refused), HostError::Said(_)));
    assert_eq!(sorted(refused).to_string(), refused);
    assert!(matches!(
        sorted("Server error at 3041a2b (HTTP 500)"),
        HostError::Said(_)
    ));
    assert!(matches!(sorted("Not Found"), HostError::Said(_)));
    assert!(matches!(
        sorted("request 404 failed (HTTP 404) later"),
        HostError::Said(_)
    ));
}

#[test]
fn only_a_status_from_500_to_599_is_a_server_error() {
    for line in ["Oops (HTTP 500)", "Bad Gateway (HTTP 502)", "x (HTTP 599)"] {
        assert!(HostError::is_server_error(line), "{line}");
    }
    for line in [
        "Bad credentials (HTTP 401)",
        "Too Many Requests (HTTP 429)",
        "x (HTTP 499)",
        "x (HTTP 600)",
        "acme/orders#502 is locked (HTTP 403)",
        "gh cannot run: no such file",
    ] {
        assert!(!HostError::is_server_error(line), "{line}");
    }
}

#[test]
fn a_status_number_makes_the_kind() {
    assert!(matches!(
        HostError::from_status(404, "Not Found".into()),
        HostError::Gone(_)
    ));
    assert!(matches!(
        HostError::from_status(304, String::new()),
        HostError::NotModified(_)
    ));
    let refused = HostError::from_status(403, "orders#404 (HTTP 403)".into());
    assert!(matches!(refused, HostError::Said(_)));
    assert_eq!(refused.to_string(), "orders#404 (HTTP 403)");
}
