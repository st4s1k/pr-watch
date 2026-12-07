use crate::process::Failed;
use crate::session::{AttachError, ClientError, EnvError, HostError, StartError};
use crate::{
    ChatError, CheckoutsError, ClaudeError, ConfigError, GitError, GithubError, HereError,
    OpenError, PlanError, ProgramsError, StoreError, TableError, TurnError,
};
use prw_types::statedir::NoHome;
use prw_types::SettingsError;

#[test]
fn errors_keep_their_words() {
    assert_eq!(
        GithubError::NoGh.to_string(),
        "gh is not installed: PR Watch reads GitHub through it"
    );
    assert_eq!(
        GithubError::GhTimedOut.to_string(),
        "gh did not answer in time"
    );
    let json = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
    let words = json.to_string();
    let garbled = GithubError::Garbled {
        what: "GitHub's reviews".into(),
        why: json,
    };
    assert_eq!(garbled.to_string(), format!("GitHub's reviews: {words}"));
    assert_eq!(
        GithubError::NotJson.to_string(),
        "GitHub's answer is not JSON"
    );
    let failed = std::io::Error::other("it failed");
    let gone = || std::io::Error::other("it is gone");
    assert_eq!(
        AttachError::Io {
            step: "the screen watcher did not start",
            why: gone()
        }
        .to_string(),
        "the screen watcher did not start: it is gone"
    );
    assert_eq!(
        ChatError::from(rusqlite::Error::InvalidQuery).to_string(),
        format!("pr-watch.db: {}", rusqlite::Error::InvalidQuery)
    );
    assert!(EnvError::from(getrandom::Error::UNSUPPORTED)
        .to_string()
        .starts_with("no random bytes: "));
    assert_eq!(
        ChatError::ChatId(getrandom::Error::UNSUPPORTED).to_string(),
        getrandom::Error::UNSUPPORTED.to_string()
    );
    assert_eq!(TurnError::Said("it said".into()).to_string(), "it said");
    assert_eq!(
        StoreError::NotMade {
            folder: "/x".into(),
            why: failed,
        }
        .to_string(),
        "cannot make /x: it failed"
    );
    let query = rusqlite::Error::InvalidQuery;
    let words = query.to_string();
    let (opened, read) = (
        StoreError::NotOpened {
            path: "/db".into(),
            why: rusqlite::Error::InvalidQuery,
        },
        StoreError::NotRead {
            path: "/db".into(),
            why: query,
        },
    );
    assert_eq!(opened.to_string(), format!("/db cannot be opened: {words}"));
    assert_eq!(read.to_string(), format!("/db cannot be read: {words}"));
    assert_eq!(GitError::Git("git said".into()).to_string(), "git said");
    assert_eq!(
        CheckoutsError::Unsaved("/w".into()).to_string(),
        "Unsaved changes left from an earlier session: /w"
    );
    assert_eq!(
        GitError::NoGit.to_string(),
        "git is not installed: PR Watch pushes through it"
    );
    assert_eq!(
        EnvError::NoClaude.to_string(),
        "claude is not installed: PR Watch's sessions run it"
    );
    assert_eq!(
        NoHome.to_string(),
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
            OpenError::OpenerNotStarted(io()).into(),
            "the system's opener did not start: it is gone".into(),
        ),
        (
            OpenError::OpenerFailed("/o".into()).into(),
            "the system's opener failed for /o".into(),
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
        (ChatError::ChatNotKept.into(), "the chat was not kept".into()),
        (
            CheckoutsError::OwnerWorking("/w".into()).into(),
            "/w has changes: its owner is working there".into(),
        ),
        (
            CheckoutsError::NoCheckout("o/r#1".into()).into(),
            "o/r#1: there is no checkout to move".into(),
        ),
        (
            CheckoutsError::Clash("o/r#1".into()).into(),
            "o/r#1: your changes clash with the PR's new head; they are left as they were".into(),
        ),
        (
            CheckoutsError::NotRemoved {
                at: "/w".into(),
                why: io(),
            }
            .into(),
            "cannot remove /w: it is gone".into(),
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
            "prw host needs a command after --".into(),
        ),
        (
            StartError::AlreadyRunning("s1".into()).into(),
            "session s1 is running".into(),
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
            AttachError::NoTerminal.into(),
            "prw attach needs a terminal".into(),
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
        (HostError::NoPty("why".into()).into(), "no terminal: why".into()),
        (
            HostError::CannotRun {
                command: "claude".into(),
                why: "why".into(),
            }
            .into(),
            "cannot run claude: why".into(),
        ),
        (HostError::NoReader("why".into()).into(), "no reader: why".into()),
        (HostError::NoWriter("why".into()).into(), "no writer: why".into()),
    ];
    for (error, words) in said {
        assert_eq!(error.to_string(), words);
    }
}

#[test]
fn gh_answers_are_sorted() {
    let sorted = |line: &str| GithubError::from_gh(Failed::Said(line.into()));
    assert!(matches!(
        GithubError::from_gh(Failed::TimedOut),
        GithubError::GhTimedOut
    ));
    assert!(matches!(
        sorted("HTTP 404: Not Found"),
        GithubError::Gone(_)
    ));
    let line = "GraphQL: Could not resolve to a node with the global id of 'x'";
    assert!(matches!(sorted(line), GithubError::NoNode(_)));
    assert_eq!(sorted(line).to_string(), line);
    assert!(matches!(
        sorted("gh: HTTP 304"),
        GithubError::NotModified(_)
    ));
    assert!(matches!(sorted("HTTP 500"), GithubError::Gh(_)));
    assert_eq!(sorted("HTTP 500").to_string(), "HTTP 500");
}
