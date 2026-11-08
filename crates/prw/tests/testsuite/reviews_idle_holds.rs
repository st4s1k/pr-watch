//! An idle session of another kind whose job has ended no longer holds a PR from its review: the review closes it, as
//! it does an older review, and starts. A working one, one that waits for an approval, one that waits for an answer
//! and one with a terminal open still hold it, and the queued card names the holder and when it was last heard.
//! `prw` runs as a program with the fake gh and the fake claude.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::reviewsworld::{check, CONFIG, T1, T1_10, T1_5};
use common::server::Server;
use common::{tag_env, World};
use serde_json::{json, Value};

const T1_17: &str = "2026-11-02T10:17:00Z";
const FIX: &str = "orders-201-fix";

fn config() -> String {
    CONFIG
        .replace("\"prs\": 1", "\"prs\": 2")
        .replace("\"max_per_day\": 2", "\"max_per_day\": 9")
}

fn github(w: &World) {
    let prs = [(
        201,
        node(
            201,
            "ann",
            "Fix a thing",
            json!({"additions": 12, "deletions": 0, "headRefOid": "h201"}),
        ),
    )];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "201\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
}

fn fix_session(w: &World) -> String {
    let at = w.folder("fix");
    let said = w.start(
        "fix",
        "fix",
        &[
            "--repo",
            "orders",
            "--folder",
            at.to_str().unwrap(),
            "--pr",
            "201",
        ],
    );
    assert_eq!(said["result"], "started", "{said}");
    said["id"].as_str().unwrap().to_string()
}

fn log(w: &World) -> String {
    std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default()
}

fn queued(w: &World, now: &str) -> Value {
    let (args, log) = (w.log("rev-args"), w.log("rev"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    let server = Server::start(&w.s, &env);
    let state = server.api("GET", "/api/status", &json!({})).json();
    server.stop();
    state["repos"][0]["prs"][0]["queued"].clone()
}

fn review_live(w: &World) -> bool {
    w.sessions()
        .iter()
        .any(|one| one["id"].as_str().unwrap().starts_with("orders-201-review"))
}

#[test]
fn an_idle_fix_session_whose_job_ended_does_not_hold_the_review() {
    let w = World::new(&config());
    github(&w);
    let fix = fix_session(&w);
    assert_eq!(fix, FIX);
    assert_eq!(w.event("idle", &fix, "stop", "{}").code, 0);
    check(&w, T1);
    assert!(review_live(&w), "the review started: {}", log(&w));
    assert_eq!(w.state_of(&fix), "ended", "the fix session closed for it");
    assert!(
        log(&w).contains("orders#201: orders-201-fix closed: its job ended, the review starts"),
        "{}",
        log(&w)
    );
    assert!(!log(&w).contains("the review did not start"), "{}", log(&w));
}

#[test]
fn a_working_fix_session_holds_the_review_and_the_card_names_it() {
    let w = World::new(&config());
    github(&w);
    let fix = fix_session(&w);
    *w.now.borrow_mut() = T1.into();
    let tool = r#"{"tool_name": "Read", "tool_input": {}}"#;
    assert_eq!(w.event("idle", &fix, "tool", tool).code, 0);
    check(&w, T1_5);
    assert!(!review_live(&w));
    assert_eq!(w.state_of(&fix), "working");
    assert!(
        log(&w).contains("orders#201: the review did not start: orders-201-fix holds orders#201"),
        "{}",
        log(&w)
    );
    let held = queued(&w, T1_5)["blockedBy"].clone();
    assert_eq!(held["session"], FIX, "{held}");
    assert_eq!(held["state"], "working");
    assert_eq!(held["at"], T1, "when it was last heard");

    // a hold is no fault: queued past 10 minutes, the pass makes no record in Errors
    check(&w, "2026-11-02T10:16:00Z");
    let errors = w.s.prw(&["errors", "--json"]).json()["errors"].to_string();
    assert!(!errors.contains("review-start:"), "{errors}");

    // it stops: the next check closes it and starts the review, and the card's line is gone
    *w.now.borrow_mut() = T1_17.into();
    assert_eq!(w.event("idle", &fix, "stop", "{}").code, 0);
    check(&w, T1_17);
    assert!(review_live(&w), "{}", log(&w));
}

#[test]
fn a_fix_session_that_waits_for_approval_or_for_an_answer_holds_the_review() {
    let w = World::new(&config());
    github(&w);
    let fix = fix_session(&w);
    *w.now.borrow_mut() = T1.into();
    assert_eq!(w.event("idle", &fix, "approval", "{}").code, 0);
    check(&w, T1_5);
    assert!(!review_live(&w));
    assert_eq!(queued(&w, T1_5)["blockedBy"]["state"], "waits_for_approval");

    // idle, but it said it waits for the maintainer
    assert_eq!(w.event("idle", &fix, "stop", "{}").code, 0);
    *w.now.borrow_mut() = T1_5.into();
    let said = w.run(
        &[
            ("PR_WATCH_BACKGROUND", &fix),
            ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ],
        "",
        &[
            "now",
            "orders",
            "201",
            "Asked a question",
            "--waits",
            "an answer",
            "--on",
            "you",
        ],
    );
    assert_eq!(said.code, 0, "{}{}", said.out, said.err);
    check(&w, T1_10);
    assert!(!review_live(&w), "{}", log(&w));
    assert_eq!(w.state_of(&fix), "idle");
    assert_eq!(queued(&w, T1_10)["blockedBy"]["state"], "waits_for_answer");
}
