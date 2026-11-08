//! A worker is one PR's whole review flow, end to end: `prw` runs as a program with the fake gh and the fake claude.
//! Idle sessions and ticket sessions hold no worker and no count of live sessions holds a review back; a PR whose fix
//! session works holds the worker and the queued review of another PR says it waits; a new push closes the PR's older
//! review session first, unless a message reached it; the page's presses answer with the state; End session closes a
//! finished review's session of a merged PR.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::reviewsworld::{check, prw, CONFIG, T1, T1_10, T1_5};
use common::server::Server;
use common::{tag_env, wait, World};
use serde_json::{json, Value};

fn config(workers: u32) -> String {
    CONFIG
        .replace("\"prs\": 1", &format!("\"prs\": {workers}"))
        .replace("\"max_per_day\": 2", "\"max_per_day\": 9")
}

/// GitHub's world: orders 201 (head `head`) and 202 of others; 201 is gone from the open list when `merged`.
fn github(w: &World, head: &str, merged: bool) {
    let prs = [
        (
            201,
            node(
                201,
                "ann",
                "Fix a thing",
                json!({"additions": 12, "deletions": 0, "headRefOid": head, "merged": merged}),
            ),
        ),
        (
            202,
            node(
                202,
                "bob",
                "Fix a thing",
                json!({"additions": 20, "deletions": 0}),
            ),
        ),
    ];
    let open = if merged { "202\n" } else { "201\n202\n" };
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], open.into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
            answer(&["api", "repos/acme/orders/pulls/201"], &[], format!("open\t{head}\tann\tmain\n")),
            answer(&["api", "repos/acme/orders/pulls/201/reviews"], &["event=REQUEST_CHANGES"], "9001\n".into()),
            answer(&["api", "repos/acme/orders/pulls/201/reviews"], &["event=COMMENT"], "9002\n".into()),
            answer(&["api", "repos/acme/orders/pulls/201/reviews/9001"], &[], "{}".into()),
            answer(&["api", "repos/acme/orders/pulls/201/reviews/9001/dismissals"], &[], "{}".into()),
            answer(&["api", "repos/acme/orders/issues/201/comments"], &[], "7001\n".into()),
        ]})
        .to_string(),
    );
}

fn serve(w: &World, now: &str) -> Server {
    let (args, log) = (w.log("rev-args"), w.log("rev"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    Server::start(&w.s, &env)
}

fn status(server: &Server) -> Value {
    server.api("GET", "/api/status", &json!({})).json()
}

fn reason(state: &Value, number: u64) -> String {
    let found = state["repos"][0]["prs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["number"] == number)
        .cloned()
        .unwrap_or_else(|| panic!("no PR {number}"));
    found["reason"].as_str().unwrap_or_default().to_string()
}

fn log(w: &World) -> String {
    std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default()
}

fn ids(w: &World) -> Vec<String> {
    let mut ids: Vec<String> = w
        .sessions()
        .iter()
        .map(|one| one["id"].as_str().unwrap().to_string())
        .collect();
    ids.sort();
    ids
}

fn start(w: &World, tag: &str, kind: &str, flags: &[&str]) -> String {
    let at = w.folder(tag);
    let mut all = vec!["--repo", "orders", "--folder", at.to_str().unwrap()];
    all.extend_from_slice(flags);
    let said = w.start(tag, kind, &all);
    assert_eq!(said["result"], "started", "{tag}: {said}");
    said["id"].as_str().unwrap().to_string()
}

#[test]
fn idle_sessions_and_a_ticket_session_hold_no_worker_and_nothing_closes() {
    let w = World::new(&config(1));
    github(&w, "h201", false);
    // the fix session of one PR, the plan session of a ticket and the review session of another PR: all idle
    let idle = [
        start(&w, "fix", "fix", &["--pr", "202"]),
        start(&w, "plan", "plan", &["--ticket", "API-4934"]),
        start(&w, "old", "review", &["--pr", "203"]),
    ];
    for id in &idle {
        assert_eq!(w.event("idle", id, "stop", "{}").code, 0);
    }
    check(&w, T1);
    // the review of 201 starts at once; none of the four sessions closes
    let live = ids(&w);
    assert_eq!(live.len(), 4, "{live:?}");
    assert!(live.contains(&"orders-201-review".to_string()), "{live:?}");
    for id in &idle {
        assert!(live.contains(id), "{id} stays: {live:?}");
    }
    let server = serve(&w, T1);
    let state = status(&server);
    assert_eq!(
        state["background"]["runs"],
        json!({"prs": ["orders#201"], "mine": []})
    );
    server.stop();
}

#[test]
fn a_working_fix_session_holds_the_worker_and_the_queued_review_says_it_waits() {
    let w = World::new(&config(1));
    github(&w, "h201", false);
    let fix = start(&w, "fix", "fix", &["--pr", "202"]);
    check(&w, T1);
    let server = serve(&w, T1);
    let state = status(&server);
    assert_eq!(
        state["background"]["runs"],
        json!({"prs": ["orders#202"], "mine": []}),
        "the PR counts once, whatever its sessions"
    );
    // the old app's words win: a new PR reads "New PR by <name>" while it waits too (the parity run of 2026-11-06)
    assert_eq!(reason(&state, 201), "New PR by Name of ann");
    // 202 holds the worker already: it needs no other, so its card does not say it waits
    assert_eq!(reason(&state, 202), "New PR by Name of bob");
    assert!(!ids(&w).contains(&"orders-201-review".to_string()));

    // the fix session ends: the worker is free and the review starts at the next check
    w.s.prw(&["send", &fix, "quit"]);
    assert!(wait(|| w.session(&fix).is_none()));
    check(&w, T1_5);
    assert!(ids(&w).contains(&"orders-201-review".to_string()));
    server.stop();
}

#[test]
fn a_new_push_closes_the_older_review_session_unless_a_message_reached_it() {
    let w = World::new(&config(2));
    github(&w, "h201", false);
    check(&w, T1);
    let as_session = |now: &str, words: &[&str]| {
        *w.now.borrow_mut() = now.into();
        let run = w.run(
            &[
                ("PR_WATCH_BACKGROUND", "orders-201-review"),
                ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ],
            "",
            words,
        );
        assert_eq!(run.code, 0, "{}", run.err);
    };
    as_session(T1, &["review", "start-pass", "orders", "201"]);
    as_session(
        T1,
        &[
            "review",
            "end-pass",
            "orders",
            "201",
            "--head",
            "h201",
            "--verdict",
            "comment",
        ],
    );
    assert_eq!(w.event("idle", "orders-201-review", "stop", "{}").code, 0);

    // a new push; a message reached the session since its pass ended: it stays and the review waits
    github(&w, "h201b", false);
    let tool = r#"{"tool_name": "Read", "tool_input": {}}"#;
    *w.now.borrow_mut() = T1_5.into();
    assert_eq!(w.event("idle", "orders-201-review", "tool", tool).code, 0);
    check(&w, T1_10);
    assert!(
        log(&w)
            .contains("orders#201: the review did not start: orders-201-review holds orders#201"),
        "{}",
        log(&w)
    );
    assert_eq!(w.state_of("orders-201-review"), "working");

    // idle again: the next check closes it and starts the new review
    *w.now.borrow_mut() = T1_10.into();
    assert_eq!(w.event("idle", "orders-201-review", "stop", "{}").code, 0);
    check(&w, T1_10);
    assert!(
        log(&w).contains("orders#201: orders-201-review closed: replaced by a newer review"),
        "{}",
        log(&w)
    );
    assert_eq!(w.state_of("orders-201-review"), "ended");
    let live = ids(&w);
    assert_eq!(live.len(), 2, "{live:?}");
    assert!(live[0].starts_with("orders-201-review-"), "{live:?}");
    assert_eq!(live[1], "orders-202-review");
}

#[test]
fn a_review_session_just_started_for_the_pass_is_not_closed_as_replaced_by_it() {
    // a second start of the same pass finds the first one's session still starting: it holds the PR, nothing closes
    let w = World::new(&config(2));
    github(&w, "h201", false);
    let first = start(&w, "first", "review", &["--pr", "201"]);
    assert_eq!(first, "orders-201-review");
    check(&w, T1);
    assert_eq!(w.state_of(&first), "working");
    assert!(
        !log(&w).contains("closed: replaced by a newer review"),
        "{}",
        log(&w)
    );
    let live: Vec<String> = ids(&w)
        .into_iter()
        .filter(|id| id.contains("201"))
        .collect();
    assert_eq!(live, [first], "one session for the pass: {live:?}");
}

#[test]
fn the_presses_answer_with_the_state_and_end_session_closes_a_merged_prs_session() {
    let w = World::new(&config(1));
    github(&w, "h201", false);
    check(&w, T1);
    let as_session = |words: &[&str]| {
        *w.now.borrow_mut() = T1.into();
        let run = w.run(
            &[
                ("PR_WATCH_BACKGROUND", "orders-201-review"),
                ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ],
            "",
            words,
        );
        assert_eq!(run.code, 0, "{}", run.err);
    };
    as_session(&["review", "start-pass", "orders", "201"]);
    as_session(&[
        "review",
        "end-pass",
        "orders",
        "201",
        "--head",
        "h201",
        "--verdict",
        "comment",
    ]);
    assert_eq!(w.event("idle", "orders-201-review", "stop", "{}").code, 0);
    // the PR merged: it is not open any more
    github(&w, "h201", true);
    let _ = prw(&w, T1_5, &["check", "--once"]);

    let server = serve(&w, T1_5);
    let press = |body: Value| server.api("POST", "/api/action", &body).json();
    let closed = press(json!({"action": "review-close", "repo": "orders", "pr": 201}));
    assert_eq!(closed["ok"], true, "{closed}");
    assert_eq!(closed["message"], "orders #201: its session is closed");
    assert_eq!(w.state_of("orders-201-review"), "ended");
    let stop = press(json!({"action": "review-stop", "repo": "orders", "pr": 201}));
    assert_eq!(stop["ok"], false);
    assert_eq!(stop["message"], "orders #201: no review to stop");
    assert!(
        stop["status"]["background"].is_object(),
        "a refusal carries the state too"
    );

    // the plus button keeps the number pressed; the raise asks with its words
    let ask = press(json!({"action": "at-once", "queue": "prs", "n": 2}));
    assert_eq!(ask["ask"]["title"], "Add another PR-review worker?");
    assert_eq!(
        ask["ask"]["sub"],
        "2 reviews would run at the same time, each using your Claude usage."
    );
    let two = press(json!({"action": "at-once", "queue": "prs", "n": 2, "ack": true}));
    assert_eq!(two["status"]["background"]["atOnce"]["prs"], 2, "{two}");
    let three = press(json!({"action": "at-once", "queue": "prs", "n": 3, "ack": true}));
    assert_eq!(three["status"]["background"]["atOnce"]["prs"], 3, "{three}");
    server.stop();
}
