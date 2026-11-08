//! Sessions in prw, part 4 end to end: a session's hooks (`prw event`) move its state in pr-watch.db, a done closes
//! it, a new finding resumes it with Claude's own id, a crash restarts it once, an idle one ends. The program in the
//! host is the testkit's fake tty, installed as `claude`.
use crate::common;

use common::{flag, wait, World, CONFIG};
use rusqlite::params;
use serde_json::Value;

const T0: &str = "2026-11-02T10:00:00Z";
const T1: &str = "2026-11-02T10:00:20Z";
const T2: &str = "2026-11-02T10:00:40Z";
const LATE: &str = "2026-11-02T10:31:00Z";
const ID: &str = "API-1-orders-121-fix";

fn fix(w: &World, tag: &str, input: &str) -> Value {
    let folder = w.folder("orders-121");
    let mut flags = vec![
        "--repo",
        "orders",
        "--pr",
        "121",
        "--ticket",
        "API-1",
        "--folder",
        folder.to_str().unwrap(),
    ];
    if !input.is_empty() {
        flags.extend(["--input", input]);
    }
    w.start(tag, "fix", &flags)
}

/// The program of the session ends, as when Claude exits.
fn program_ends(w: &World) {
    w.s.prw(&["send", ID, "quit"]);
    assert!(wait(|| w.sessions().is_empty()), "the host ended");
}

#[test]
fn a_sessions_hooks_move_its_state_and_a_done_closes_it_and_a_finding_resumes_it() {
    let w = World::new(CONFIG);
    *w.now.borrow_mut() = T0.into();
    assert_eq!(fix(&w, "a", "")["id"], ID);
    let claude = w.session(ID).unwrap()["claude"]
        .as_str()
        .unwrap()
        .to_string();

    // Its Notification and Stop show as its state, with the line the card shows.
    assert_eq!(w.event("a", ID, "approval", "").code, 0);
    assert_eq!(w.session(ID).unwrap()["state"], "waits_for_approval");
    let stop = r#"{"last_assistant_message": "Staged two fixes.\nThe tests pass."}"#;
    assert_eq!(w.event("a", ID, "stop", stop).code, 0);
    let idle = w.session(ID).unwrap();
    assert_eq!(idle["state"], "idle");
    assert_eq!(idle["now"], "Staged two fixes. The tests pass.");
    let tool = r#"{"tool_name": "Bash", "tool_input": {"command": "cargo test", "description": "Run the tests"}}"#;
    assert_eq!(w.event("a", ID, "tool", tool).code, 0);
    let working = w.session(ID).unwrap();
    assert_eq!(working["state"], "working");
    assert_eq!(working["tool"], "Run the tests");
    assert!(working["tool_at"].as_str().unwrap().ends_with('Z'));
    assert!(
        w.event("a", ID, "bogus", "").code != 0,
        "a word it does not know"
    );

    // The launch carries the hooks.
    let args = &w.launched("a")["args"];
    let settings: Value =
        serde_json::from_str(flag(args.as_array().unwrap(), "--settings")).unwrap();
    for (hook, word) in [
        ("Stop", "stop"),
        ("SessionEnd", "end"),
        ("PostToolUse", "tool"),
    ] {
        let command = settings["hooks"][hook][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        assert!(
            command.contains(&format!("event {ID} {word}")),
            "{hook}: {command}"
        );
    }
    let notes = settings["hooks"]["Notification"].to_string();
    assert!(notes.contains("permission_prompt") && notes.contains(&format!("event {ID} approval")));
    assert!(notes.contains("idle_prompt") && notes.contains(&format!("event {ID} idle")));

    // Its owner's done closes it: the host ends and the record is ended.
    *w.now.borrow_mut() = T1.into();
    done(&w, ID, T1);
    assert_eq!(w.event("a", ID, "stop", stop).code, 0);
    assert!(wait(|| w.sessions().is_empty()), "closed");
    assert_eq!(w.state_of(ID), "ended");

    // A new finding resumes it, with Claude's own id, in a new host.
    *w.now.borrow_mut() = T2.into();
    let again = fix(&w, "b", "A new finding: the name is wrong.");
    assert_eq!(
        (again["result"].as_str(), again["id"].as_str()),
        (Some("started"), Some(ID))
    );
    let second = w.launched("b");
    let args = second["args"].as_array().unwrap();
    assert_eq!(flag(args, "--resume"), claude);
    assert!(!args.iter().any(|arg| arg == "--session-id"), "{args:?}");
    assert_eq!(args.last().unwrap(), "A new finding: the name is wrong.");
    assert_eq!(w.session(ID).unwrap()["claude"], claude.as_str());
    assert_eq!(w.sheet().len(), 1, "one record for the session");
    // The done before the resume is not this run's done.
    assert_eq!(w.event("b", ID, "stop", stop).code, 0);
    assert_eq!(w.session(ID).unwrap()["state"], "idle");

    // A SessionEnd with no done starts it again once, then it is Stopped.
    program_ends(&w);
    assert_eq!(w.event("c", ID, "end", "").code, 0);
    assert!(wait(|| w.session(ID).is_some()), "started again");
    let args = w.launched("c")["args"].clone();
    assert_eq!(flag(args.as_array().unwrap(), "--resume"), claude);
    assert_eq!(w.session(ID).unwrap()["state"], "working");
    program_ends(&w);
    assert_eq!(w.event("c", ID, "end", "").code, 0);
    assert_eq!(w.state_of(ID), "ended");
    assert!(w.sessions().is_empty(), "not started a second time");
}

/// The owner reports its done: a row of `dones`, as `prw state done` writes it.
fn done(w: &World, job: &str, at: &str) {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    db.execute(
        "INSERT INTO dones (key, job, outcome, at, taken) VALUES ('orders#121', ?1, 'staged', ?2, 1)",
        params![job, prw_core::clock::parse(at).unwrap()],
    )
    .unwrap();
}

#[test]
fn an_idle_session_ends_after_its_time_and_gives_its_place_back() {
    let w = World::new(CONFIG);
    *w.now.borrow_mut() = T0.into();
    fix(&w, "a", "");
    assert_eq!(w.event("a", ID, "stop", "").code, 0);

    // Not yet: another job starts and both run.
    *w.now.borrow_mut() = "2026-11-02T10:20:00Z".into();
    let folder = w.folder("orders-9");
    let flags = [
        "--repo",
        "orders",
        "--pr",
        "9",
        "--folder",
        folder.to_str().unwrap(),
    ];
    assert_eq!(w.start("b", "fix", &flags)["result"], "started");
    assert_eq!(w.sessions().len(), 2);

    // Past its time the idle one ends; the working one stays.
    *w.now.borrow_mut() = LATE.into();
    assert_eq!(w.event("b", "orders-9-fix", "tool", "").code, 0);
    let flags = [
        "--repo",
        "orders",
        "--pr",
        "10",
        "--folder",
        folder.to_str().unwrap(),
    ];
    assert_eq!(w.start("c", "fix", &flags)["result"], "started");
    assert_eq!(w.state_of(ID), "ended");
    let live: Vec<String> = w
        .sessions()
        .iter()
        .map(|one| one["id"].as_str().unwrap().into())
        .collect();
    assert_eq!(live.len(), 2, "{live:?}");
    assert!(!live.contains(&ID.to_string()), "{live:?}");
}
