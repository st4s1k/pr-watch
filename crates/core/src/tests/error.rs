use super::Error;
use crate::process::Failed;

#[test]
fn errors_keep_their_words() {
    assert_eq!(
        Error::NoGh.to_string(),
        "gh is not installed: PR Watch reads GitHub through it"
    );
    assert_eq!(Error::GhTimedOut.to_string(), "gh did not answer in time");
    let json = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
    let words = json.to_string();
    let garbled = Error::Garbled {
        what: "GitHub's reviews".into(),
        why: json,
    };
    assert_eq!(garbled.to_string(), format!("GitHub's reviews: {words}"));
    assert_eq!(Error::NotJson.to_string(), "GitHub's answer is not JSON");
    let failed = std::io::Error::other("it failed");
    let gone = || std::io::Error::other("it is gone");
    assert_eq!(Error::from(gone()).to_string(), "it is gone");
    assert_eq!(
        Error::from(rusqlite::Error::InvalidQuery).to_string(),
        format!("pr-watch.db: {}", rusqlite::Error::InvalidQuery)
    );
    assert!(Error::from(getrandom::Error::UNSUPPORTED)
        .to_string()
        .starts_with("no random bytes: "));
    assert_eq!(
        Error::ChatId(getrandom::Error::UNSUPPORTED).to_string(),
        getrandom::Error::UNSUPPORTED.to_string()
    );
    assert_eq!(Error::Said("it said".into()).to_string(), "it said");
    assert_eq!(
        Error::from(crate::wire::refused("kept")).to_string(),
        "kept"
    );
    assert_eq!(
        Error::NotMade {
            folder: "/x".into(),
            why: failed,
        }
        .to_string(),
        "cannot make /x: it failed"
    );
    let query = rusqlite::Error::InvalidQuery;
    let words = query.to_string();
    let (opened, read) = (
        Error::NotOpened {
            path: "/db".into(),
            why: rusqlite::Error::InvalidQuery,
        },
        Error::NotRead {
            path: "/db".into(),
            why: query,
        },
    );
    assert_eq!(opened.to_string(), format!("/db cannot be opened: {words}"));
    assert_eq!(read.to_string(), format!("/db cannot be read: {words}"));
    assert_eq!(Error::Git("git said".into()).to_string(), "git said");
    assert_eq!(
        Error::Unsaved("/w".into()).to_string(),
        "Unsaved changes left from an earlier session: /w"
    );
    assert_eq!(
        Error::NoGit.to_string(),
        "git is not installed: PR Watch pushes through it"
    );
    assert_eq!(
        Error::NoClaude.to_string(),
        "claude is not installed: PR Watch's sessions run it"
    );
    assert_eq!(
        Error::NoHome.to_string(),
        "the home folder is not known: set PRW_STATE_DIR or pass --state-dir"
    );
    assert_eq!(
        Error::NotRunning("s1".into()).to_string(),
        "no session s1 is running"
    );
    assert_eq!(
        Error::Session {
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
    let said: Vec<(Error, String)> = vec![
        (Error::GitNotRun(io()), "git cannot run: it is gone".into()),
        (Error::NoClaudeCode, "Claude Code was not found".into()),
        (Error::NoUserHome, "the home folder is not known".into()),
        (
            Error::NotSettings("/s".into()),
            "/s is not a settings object".into(),
        ),
        (
            Error::NotValidJson {
                path: "/s".into(),
                why: json(),
            },
            format!("/s is not valid JSON ({json_words})"),
        ),
        (
            Error::Unreadable {
                path: "/s".into(),
                why: io(),
            },
            "/s is not valid JSON (it is gone)".into(),
        ),
        (
            Error::BackupNotKept(io()),
            "the backup is not kept: it is gone".into(),
        ),
        (
            Error::NotWritten {
                path: "/s".into(),
                why: io(),
            },
            "/s is not written: it is gone".into(),
        ),
        (
            Error::CannotWrite {
                path: "/s".into(),
                why: io(),
            },
            "/s cannot be written: it is gone".into(),
        ),
        (Error::NoSetting, "which setting?".into()),
        (
            Error::NotSaved {
                path: "/s".into(),
                why: io(),
            },
            "/s is not saved: it is gone".into(),
        ),
        (
            Error::OpenerNotStarted(io()),
            "the system's opener did not start: it is gone".into(),
        ),
        (
            Error::OpenerFailed("/o".into()),
            "the system's opener failed for /o".into(),
        ),
        (
            Error::NoOwnPlace(io()),
            "prw's own place is not known: it is gone".into(),
        ),
        (
            Error::NoApp,
            "this copy has a VERSION file but is in no .app: it cannot swap itself".into(),
        ),
        (
            Error::NotHere,
            "this copy is neither the app nor a git checkout: it does not update itself".into(),
        ),
        (
            Error::NoUpstream,
            "the current branch has no upstream; set update_branch (e.g. main)".into(),
        ),
        (
            Error::NoFolder {
                name: "o/r".into(),
                short: "r".into(),
            },
            "no folder of yours for o/r: none at ~/Workspace/r, and none set in the repo's card in Settings › Repos & rules".into(),
        ),
        (
            Error::FolderGone {
                name: "o/r".into(),
                folder: "/f".into(),
            },
            "your folder of o/r, /f, is gone: set another in the repo's card in Settings › Repos & rules".into(),
        ),
        (Error::ChatNotKept, "the chat was not kept".into()),
        (
            Error::OwnerWorking("/w".into()),
            "/w has changes: its owner is working there".into(),
        ),
        (
            Error::NoCheckout("o/r#1".into()),
            "o/r#1: there is no checkout to move".into(),
        ),
        (
            Error::Clash("o/r#1".into()),
            "o/r#1: your changes clash with the PR's new head; they are left as they were".into(),
        ),
        (
            Error::NotRemoved {
                at: "/w".into(),
                why: io(),
            },
            "cannot remove /w: it is gone".into(),
        ),
        (
            Error::TurnTimedOut("the turn".into()),
            "the turn went past its time limit".into(),
        ),
        (
            Error::RowNamesNoState {
                table: table("t"),
                event: table("e"),
                id: table("x"),
            },
            "t: row 'e' names x, no state".into(),
        ),
        (
            Error::Unreached {
                table: table("t"),
                state: table("s"),
            },
            "t: s is never reached".into(),
        ),
        (
            Error::NoWayOut {
                table: table("t"),
                state: table("s"),
            },
            "t: s is not an end and has no way out".into(),
        ),
        (
            Error::SharedId(table("t")),
            "t: two states share an id".into(),
        ),
        (
            Error::NoSender {
                table: table("t"),
                link: table("l"),
            },
            "t: l has no sender".into(),
        ),
        (
            Error::NoLinkEvent {
                table: table("t"),
                event: table("e"),
            },
            "t: e is no link's event".into(),
        ),
        (Error::NoNetwork, "no network".into()),
        (Error::Http(503), "HTTP 503".into()),
        (Error::AnswerChanged, "the answer changed".into()),
        (Error::NotLoggedIn, "not logged in to Claude Code".into()),
        (
            Error::NoInstaller("https://x".into()),
            "no installer here: download it from https://x".into(),
        ),
        (
            Error::InstallerTimedOut,
            "the installer did not end in time".into(),
        ),
        (
            Error::NoCommand,
            "prw host needs a command after --".into(),
        ),
        (
            Error::AlreadyRunning("s1".into()),
            "session s1 is running".into(),
        ),
        (
            Error::HostNotStarted(io()),
            "the host does not start: it is gone".into(),
        ),
        (
            Error::EndedAtOnce("exit 1".into()),
            "the session's program ended at once: exit 1".into(),
        ),
        (
            Error::HostEndedAtOnce("exit 1".into()),
            "the host ended at once (exit 1) and kept no word on why".into(),
        ),
        (
            Error::HostSilent(std::time::Duration::from_secs(5)),
            "the host did not answer within 5s".into(),
        ),
        (
            Error::HostMissing("prw-host".into()),
            "prw-host is not next to prw".into(),
        ),
        (Error::NoTerminal, "prw attach needs a terminal".into()),
        (
            Error::BadAnswer {
                id: "s1".into(),
                why: json(),
            },
            format!("session s1: {json_words}"),
        ),
        (
            Error::NotAHost("s1".into()),
            "session s1 does not answer as a host".into(),
        ),
        (
            Error::NoAnswer("s1".into()),
            "session s1 closed without an answer".into(),
        ),
        (Error::NoPty("why".into()), "no terminal: why".into()),
        (
            Error::CannotRun {
                command: "claude".into(),
                why: "why".into(),
            },
            "cannot run claude: why".into(),
        ),
        (Error::NoReader("why".into()), "no reader: why".into()),
        (Error::NoWriter("why".into()), "no writer: why".into()),
    ];
    for (error, words) in said {
        assert_eq!(error.to_string(), words);
    }
}

#[test]
fn gh_answers_are_sorted() {
    let sorted = |line: &str| Error::from_gh(Failed::Said(line.into()));
    assert!(matches!(
        Error::from_gh(Failed::TimedOut),
        Error::GhTimedOut
    ));
    assert!(matches!(sorted("HTTP 404: Not Found"), Error::Gone(_)));
    let line = "GraphQL: Could not resolve to a node with the global id of 'x'";
    assert!(matches!(sorted(line), Error::NoNode(_)));
    assert_eq!(sorted(line).to_string(), line);
    assert!(matches!(sorted("gh: HTTP 304"), Error::NotModified(_)));
    assert!(matches!(sorted("HTTP 500"), Error::Gh(_)));
    assert_eq!(sorted("HTTP 500").to_string(), "HTTP 500");
}
