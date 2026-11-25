// One message to a Claude session (src/session/tell.rs) on a temp folder: the sessions' records in a made-up sessions folder, a
// made-up claude first on PATH (what it was given, what it printed). Never the live sessions or the app. Ported from
// runner/ts/tests/flowworld.test.mjs.
use prw_dev::session::tell::Tell;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

struct Home {
    top: PathBuf,
    sessions: PathBuf,
}

fn claude(top: &Path, says: &str) {
    let path = top.join("bin/claude");
    let body = format!(
        "#!/bin/bash\nprintf '%s\\n' \"$@\" > \"{0}/args\"\npwd > \"{0}/cwd\"\n{says}\n",
        top.display()
    );
    fs::write(&path, body).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// An empty sessions folder and a claude that prints `says`, first on PATH
fn home(name: &str, says: &str) -> Home {
    let top =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("tell-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&top);
    fs::create_dir_all(top.join("bin")).unwrap();
    let top = fs::canonicalize(top).unwrap();
    let sessions = top.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    claude(&top, says);
    std::env::set_var(
        "PATH",
        format!("{}:/usr/bin:/bin", top.join("bin").display()),
    ); // this test's process only (nextest: one each)
    Home { top, sessions }
}

impl Home {
    fn record(&self, file: &str, row: Value) {
        fs::write(self.sessions.join(file), row.to_string()).unwrap();
    }

    /// `text` to the session of that name, the run in the top folder; the clone is the folder `clone` there
    fn tell(&self, name: &str, text: &str) -> Option<String> {
        Tell::send(
            name,
            text,
            &self.top,
            &self.sessions,
            &self.top.join("clone"),
        )
    }

    fn args(&self) -> String {
        fs::read_to_string(self.top.join("args")).unwrap_or_default()
    }
}

/// This test's own pid: a live session's
fn live() -> u32 {
    std::process::id()
}

#[test]
fn a_live_session_gets_the_message_through_one_claude_run() {
    let h = home("sent", "echo SENT");
    h.record("1.json", json!({"pid": live(), "name": "dev-chat", "messagingSocketPath": "/tmp/cc-socks/1.sock", "updatedAt": 1}));
    assert_eq!(h.tell("dev-chat", "Flow: a\nFlow: b"), None);
    let args = h.args();
    assert!(
        args.contains("uds:/tmp/cc-socks/1.sock") && args.contains("Flow: a\nFlow: b"),
        "{args}"
    );
    assert!(
        args.contains("--model\nhaiku\n--tools\nSendMessage,ToolSearch\n"),
        "{args}"
    );
    assert_eq!(
        fs::read_to_string(h.top.join("cwd")).unwrap().trim(),
        h.top.display().to_string()
    ); // in the folder given
}

#[test]
fn the_newest_live_session_by_that_name_or_none() {
    let h = home("newest", "echo SENT");
    let none = Some("no live session named dev-chat".to_string());
    assert_eq!(h.tell("dev-chat", "x"), none);
    h.record("1.json", json!({"pid": 999999999, "name": "dev-chat", "messagingSocketPath": "/tmp/gone.sock", "updatedAt": 9}));
    h.record("2.json", json!({"pid": live(), "name": "other", "messagingSocketPath": "/tmp/other.sock", "updatedAt": 9}));
    assert_eq!(h.tell("dev-chat", "x"), none); // a gone one, another name
    assert!(h.args().is_empty(), "no claude ran: {}", h.args());
    h.record("3.json", json!({"pid": live(), "name": "dev-chat", "messagingSocketPath": "/tmp/old.sock", "updatedAt": 1}));
    h.record("4.json", json!({"pid": live(), "name": "dev-chat", "messagingSocketPath": "/tmp/new.sock", "updatedAt": 2}));
    fs::write(h.sessions.join("5.json"), "not json").unwrap();
    assert_eq!(h.tell("dev-chat", "x"), None);
    assert!(h.args().contains("uds:/tmp/new.sock"), "{}", h.args());
    assert_eq!(
        Tell::send(
            "dev-chat",
            "x",
            &h.top,
            &h.top.join("none"),
            &h.top.join("clone")
        ),
        none
    ); // no sessions folder
}

#[test]
fn held_counts_as_sent_and_failed_says_why() {
    let h = home("held", "echo \"HELD waits for an approval\"");
    h.record("1.json", json!({"pid": live(), "name": "dev-chat", "messagingSocketPath": "/tmp/1.sock", "updatedAt": 1}));
    assert_eq!(h.tell("dev-chat", "x"), None);
    claude(&h.top, "echo \"**FAILED** no such socket\"");
    assert_eq!(h.tell("dev-chat", "x").as_deref(), Some("no such socket"));
    claude(&h.top, "echo \"error: not logged in\" >&2; exit 1"); // an empty run
    assert_eq!(
        h.tell("dev-chat", "x").as_deref(),
        Some("error: not logged in")
    );
}

#[test]
fn the_dev_chat_is_found_by_the_clone_folder() {
    let h = home("clone", "echo SENT");
    let repo = h.top.join("clone");
    fs::create_dir_all(&repo).unwrap();
    h.record("1.json", json!({"pid": live(), "name": "topic-x", "cwd": h.top, "messagingSocketPath": "/tmp/other.sock", "updatedAt": 9}));
    assert_eq!(
        h.tell("pr-watch-dev", "x"),
        Some("no live session named pr-watch-dev".to_string())
    ); // another folder's
    h.record("2.json", json!({"pid": live(), "name": "topic-x", "cwd": repo, "messagingSocketPath": "/tmp/mine.sock", "updatedAt": 1}));
    assert_eq!(h.tell("pr-watch-dev", "x"), None); // whatever its name
    assert!(h.args().contains("uds:/tmp/mine.sock"), "{}", h.args());
}
