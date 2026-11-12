//! A review you paused keeps its session, end to end: `prw` runs as a program with the fake gh and the fake claude,
//! the clock is `PRW_NOW`. Its session is idle with no terminal on it, far past `stay_open_minutes`: it is still
//! live, the pass is Paused, and Resume types "continue" into it. A paused pass whose host died is dropped at the
//! next check. (A pass that ended closes its idle session at that time: `reviews_private_closes.rs`.)
use crate::common;

use common::reviewsworld::{check, github, running, serve, CONFIG, T1};
use common::{wait, World};
use serde_json::{json, Value};

const REVIEW: &str = "orders-201-review";
/// 45 minutes after the pause, past the 30 of `stay_open_minutes`, and five hours after it.
const T1_45: &str = "2026-11-02T10:45:00Z";
const T1_300: &str = "2026-11-02T15:00:00Z";

fn press(w: &World, now: &str, action: &str) -> Value {
    let server = serve(w, now);
    let body = json!({"action": action, "repo": "orders", "pr": 201});
    let said = server.api("POST", "/api/action", &body).json();
    server.stop();
    said
}

fn pass(w: &World) -> String {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    db.query_row(
        "SELECT state FROM states WHERE tbl = 'pass' AND key = 'orders#201'",
        [],
        |row| row.get(0),
    )
    .unwrap()
}

/// A world with workers to spare, the pass of PR 201 paused at T1 and its session idle, as Claude's hook says a
/// minute after the Esc.
fn paused() -> World {
    let w = World::new(
        &CONFIG
            .replace("\"prs\": 1", "\"prs\": 4")
            .replace("\"max_per_day\": 2", "\"max_per_day\": 9"),
    );
    github(&w);
    check(&w, T1);
    assert!(running(&w).contains(&REVIEW.to_string()));
    let said = press(&w, T1, "review-pause");
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(w.event("rev", REVIEW, "idle", "").code, 0);
    assert_eq!(w.session(REVIEW).unwrap()["state"], "idle");
    w
}

#[test]
fn a_paused_review_keeps_its_session_past_the_stay_open_time_and_resume_reaches_it() {
    let w = paused();
    let host = w.session(REVIEW).unwrap()["pid"].clone();

    check(&w, T1_45);
    check(&w, T1_300);
    let session = w.session(REVIEW).expect("the paused review's session");
    assert_eq!(session["attached"], false, "no terminal holds it open");
    assert_eq!(session["pid"], host, "the same host, not a new one");
    assert_eq!(pass(&w), "paused");

    let said = press(&w, T1_300, "review-resume");
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(pass(&w), "running");
    let typed = || std::fs::read_to_string(w.log("rev")).unwrap_or_default();
    assert!(wait(|| typed().contains("continue")), "{}", typed());
}

#[test]
fn a_paused_review_whose_host_is_gone_is_dropped_at_the_next_check() {
    let w = paused();
    let host = w.session(REVIEW).unwrap()["pid"].to_string();
    let killed = std::process::Command::new("kill")
        .args(["-9", &host])
        .status()
        .unwrap();
    assert!(killed.success());
    assert!(wait(|| w.session(REVIEW).is_none()), "the host is gone");

    check(&w, T1);
    assert_eq!(pass(&w), "ended");
    assert_eq!(w.state_of(REVIEW), "ended");
}
