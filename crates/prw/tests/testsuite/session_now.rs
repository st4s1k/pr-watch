//! A session's own line (`prw now`), its Stop hook, and the self-check's rules about them, end to end: a session
//! says what it does and what it waits for; a turn that ends with a background run and no line is sent back once; a
//! session that waits on PR Watch for over 30 minutes is a problem, and so is an error over an hour old that is
//! still seen. The clock is `PRW_NOW`.
use crate::common;

use common::guardworld::{bash, limits};
use common::World;
use serde_json::json;

const T0: &str = "2026-11-02T10:00:00Z";
const T1: &str = "2026-11-02T10:05:00Z";
const CONFIG: &str = r#"{"repos": [{"repo": "acme/orders"}], "me": "me"}"#;
const ID: &str = "fix-API-1-orders-121";

/// A session of `kind` on orders #121 (ticket API-1), in its folder; its id.
fn start(w: &World, kind: &str) -> String {
    let folder = w.folder("orders-121");
    let flags = [
        "--repo",
        "orders",
        "--pr",
        "121",
        "--ticket",
        "API-1",
        "--folder",
        folder.to_str().unwrap(),
    ];
    w.start("a", kind, &flags)["id"].as_str().unwrap().into()
}

fn fix(w: &World) {
    assert_eq!(start(w, "fix"), ID);
}

fn at(w: &World, now: &str) {
    *w.now.borrow_mut() = now.into();
}

/// A transcript whose latest turn began at T0 and started a run in the background.
fn transcript(w: &World) -> String {
    let path = w.s.home().join("transcript.jsonl");
    let user = json!({"type": "user", "timestamp": T0, "message": {"content": "go on"}});
    let run = json!({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "input": {"command": "cargo test", "run_in_background": true}}]}});
    std::fs::write(&path, format!("{user}\n{run}\n")).unwrap();
    path.to_str().unwrap().into()
}

fn stop_hook(w: &World) -> String {
    json!({"transcript_path": transcript(w), "session_id": "c1"}).to_string()
}

fn now(w: &World, words: &[&str]) -> testkit::Run {
    let mut all = vec!["now"];
    all.extend_from_slice(words);
    w.run(&[("PR_WATCH_BACKGROUND", ID)], "", &all)
}

#[test]
fn a_session_keeps_its_line_and_a_turn_with_a_run_and_no_line_is_sent_back_once() {
    let w = World::new(CONFIG);
    at(&w, T0);
    fix(&w);

    // A wait names what and who together; no words, or half a wait, is a wrong call.
    assert_eq!(
        now(&w, &["API-1", "Running the tests", "--waits", "the build"]).code,
        2
    );
    assert_eq!(now(&w, &["API-1"]).code, 2);
    let outside = w.run(&[], "", &["now", "API-1", "x"]);
    assert_eq!(outside.code, 1, "a call from outside a session of PR Watch");

    // The turn began at T0, runs a test in the background and sets no line: sent back, state unchanged.
    let path = transcript(&w);
    let hook = json!({"transcript_path": path, "session_id": "c1"}).to_string();
    let sent_back = w.event("a", ID, "stop", &hook);
    assert_eq!(sent_back.code, 2, "{}", sent_back.err);
    assert!(
        sent_back.err.contains("Say what you wait for"),
        "{}",
        sent_back.err
    );
    assert_ne!(w.session(ID).unwrap()["state"], "idle");

    // Sent back already (stop_hook_active): the turn ends.
    let active = json!({"transcript_path": path, "stop_hook_active": true}).to_string();
    assert_eq!(w.event("a", ID, "stop", &active).code, 0);

    // The session says what it waits for; the next stop lets the turn end.
    at(&w, T1);
    let said = now(
        &w,
        &[
            "API-1",
            "Running the tests",
            "--waits",
            "the build",
            "--on",
            "PR Watch",
        ],
    );
    assert_eq!(said.code, 0, "{}", said.err);
    let line = w.session(ID).unwrap();
    assert_eq!(
        (
            line["doing"].clone(),
            line["waits"].clone(),
            line["on"].clone()
        ),
        (
            json!("Running the tests"),
            json!("the build"),
            json!("PR Watch")
        )
    );
    assert_eq!(w.event("a", ID, "stop", &hook).code, 0);
    assert_eq!(w.session(ID).unwrap()["state"], "idle");

    // The line shows on the session's card; by its PR a new line replaces the old; --clear drops it.
    assert_eq!(now(&w, &["orders", "121", "Back at it"]).code, 0);
    let line = w.session(ID).unwrap();
    assert_eq!(
        (line["doing"].clone(), line["waits"].clone()),
        (json!("Back at it"), json!(""))
    );
    assert_eq!(now(&w, &["API-1", "--clear"]).code, 0);
    assert_eq!(w.session(ID).unwrap()["doing"], "");
}

#[test]
fn a_check_or_conflict_session_with_a_run_and_no_line_is_asked_and_prw_now_passes_its_guard() {
    for kind in ["check", "conflict"] {
        let w = World::new(CONFIG);
        at(&w, T0);
        let id = start(&w, kind);
        let asked = w.event("a", &id, "stop", &stop_hook(&w));
        assert_eq!(asked.code, 2, "{kind}: {}", asked.err);
        assert!(asked.err.contains("Say what you wait for"), "{}", asked.err);

        // The word it is asked to run is one of its table.
        let folder = w.folder("orders-121");
        let (folder, limits) = (
            folder.to_str().unwrap(),
            limits(kind, folder.to_str().unwrap(), &["api"]),
        );
        let call = r#"prw now API-1 "Running the tests" --waits "the build" --on "PR Watch""#;
        let run = bash(&w.s, &limits, folder, call);
        assert_eq!(run.code, 0, "{kind}: {}", run.err);
    }
}

#[test]
fn a_review_or_chat_session_with_a_run_and_no_line_is_not_asked() {
    for kind in ["review", "chat"] {
        let w = World::new(CONFIG);
        at(&w, T0);
        let id = start(&w, kind);
        let stop = w.event("a", &id, "stop", &stop_hook(&w));
        assert_eq!(stop.code, 0, "{kind}: {}", stop.err);
        assert_eq!(w.session(&id).unwrap()["state"], "idle", "{kind}");
    }
}

fn health(w: &World, when: &str) -> (i32, String) {
    at(w, when);
    let run = w.run(&[], "", &["health"]);
    (run.code, run.out)
}

const GREEN: &str = "PR Watch: green\n";

#[test]
fn a_session_waiting_on_pr_watch_over_30_minutes_is_a_problem() {
    let w = World::new(CONFIG);
    w.s.world(&crate::errors_health::health_world(
        (0, "me\n"),
        (0, "acme/orders\n"),
    ));
    at(&w, T0);
    fix(&w);

    // Waiting on someone else is no problem, however long.
    now(
        &w,
        &[
            "API-1",
            "Waiting",
            "--waits",
            "an answer",
            "--on",
            "the maintainer",
        ],
    );
    assert_eq!(health(&w, "2026-11-02T12:00:00Z"), (0, GREEN.into()));

    at(&w, T0);
    now(
        &w,
        &[
            "API-1", "Pushing", "--waits", "the push", "--on", "PR Watch",
        ],
    );
    assert_eq!(
        health(&w, "2026-11-02T10:30:00Z"),
        (0, GREEN.into()),
        "30 minutes is not over"
    );
    let (code, out) = health(&w, "2026-11-02T10:31:00Z");
    assert_eq!(code, 1, "{out}");
    assert_eq!(
        out,
        format!("session {ID} waits for PR Watch since 10:00 UTC: the push · app · waits\n")
    );
}

#[test]
fn an_error_shows_in_health_once_it_is_over_an_hour_old_and_seen_in_the_last_30_minutes() {
    let w = World::new(CONFIG);
    w.s.world(&crate::errors_health::health_world(
        (0, "me\n"),
        (0, "acme/orders\n"),
    ));
    let report = |when: &str| {
        at(&w, when);
        assert_eq!(w.run(&[], "", &["report", "the push failed"]).code, 0);
    };
    report(T0);
    assert_eq!(
        health(&w, "2026-11-02T10:20:00Z"),
        (0, GREEN.into()),
        "first seen under an hour ago"
    );
    report("2026-11-02T11:30:00Z");
    let (code, out) = health(&w, "2026-11-02T11:40:00Z");
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("the push failed")
            && out.ends_with(" · app · error\n")
            && out.contains("since 10:00 UTC"),
        "{out}"
    );
    assert_eq!(
        health(&w, "2026-11-02T12:10:00Z"),
        (0, GREEN.into()),
        "not seen for over 30 minutes"
    );
}
