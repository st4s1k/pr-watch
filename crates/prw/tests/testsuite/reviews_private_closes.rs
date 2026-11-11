//! A private review with nothing left to answer gives its place back, end to end: `prw` runs as a program with the
//! fake gh and the fake claude, the clock is `PRW_NOW`. A clean pass closes within a minute; one with findings is open
//! at 29 minutes and closes at the last mark at once; a later message starts its time again; an open terminal holds
//! it. Each close puts its reason in the action log.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::gitworld::{remote, BRANCH, TITLE};
use common::server::Server;
use common::{tag_env, wait, World};
use portable_pty::{native_pty_system, Child, CommandBuilder, PtySize};
use serde_json::{json, Value};
use std::io::Read;
use std::path::Path;

const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}}"#;
const REVIEW: &str = "ORD-5-orders-167-review";
const PRW: &str = env!("CARGO_BIN_EXE_prw");

/// Minute `min` of the test's day as the clock says it (it starts at 10:00).
fn at(min: i64) -> &'static str {
    let text = format!("2026-11-02T{:02}:{:02}:00Z", 10 + min / 60, min % 60);
    Box::leak(text.into_boxed_str())
}

fn github(w: &World, head: &str) {
    let fields = json!({"headRefOid": head, "headRefName": BRANCH});
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", TITLE, fields))]).to_string()),
        ]})
        .to_string(),
    );
}

fn prw(w: &World, now: &str, words: &[&str]) -> testkit::Run {
    *w.now.borrow_mut() = now.into();
    let (args, log) = (w.log("closes-args"), w.log("closes"));
    let mut env = tag_env(&args, &log).to_vec();
    env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
    w.run(&env, "", words)
}

fn check(w: &World, min: i64) {
    let run = prw(w, at(min), &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn serve(w: &World, min: i64) -> Server {
    let (args, log) = (w.log("closes-args"), w.log("closes"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", at(min)), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    Server::start(&w.s, &env)
}

fn press(server: &Server) {
    let body = json!({"action": "review-mine", "repo": "orders", "pr": 167});
    assert_eq!(server.api("POST", "/api/action", &body).json()["ok"], true);
}

fn mark(server: &Server, id: &str) {
    let body =
        json!({"action": "mark-finding", "repo": "orders", "pr": 167, "id": id, "mark": "done"});
    assert_eq!(server.api("POST", "/api/action", &body).json()["ok"], true);
}

/// One private pass at minute `min`: Review now, then the session's start and its end with `found`.
fn pass(w: &World, head: &str, min: i64, found: Value) {
    check(w, min);
    let server = serve(w, min);
    press(&server);
    server.stop();
    let words = |word: &str, extra: &[&str]| {
        let mut all = vec!["review", word, "orders", "167"];
        all.extend(extra);
        *w.now.borrow_mut() = at(min).into();
        w.run(&[("PR_WATCH_BACKGROUND", REVIEW)], "", &all)
    };
    let start = words("self-start", &[]);
    assert_eq!(start.code, 0, "{}", start.err);
    let file = start
        .out
        .lines()
        .find_map(|line| line.strip_prefix("findings file: "))
        .unwrap()
        .to_string();
    let text = json!({"head": head, "summary": "done", "findings": found, "fixed": []});
    std::fs::write(&file, text.to_string()).unwrap();
    let end = words("self-end", &["--file", &file]);
    assert_eq!(end.code, 0, "{}", end.err);
}

fn finding(title: &str, earlier: &str) -> Value {
    json!({"file": "b.txt", "line": 1, "title": title, "problem": "Check it.", "fix": "",
           "severity": "minor", "earlier": earlier})
}

fn alive(w: &World) -> bool {
    w.session(REVIEW).is_some()
}

fn gone(w: &World) -> bool {
    wait(|| !alive(w))
}

fn actions(w: &World) -> String {
    let all =
        std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default();
    all.lines()
        .filter(|line| line.contains("review") && !line.contains("no reviewer"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn stop(w: &World, min: i64) {
    *w.now.borrow_mut() = at(min).into();
    let run = w.event("closes", REVIEW, "stop", "");
    assert_eq!(run.code, 0, "{}", run.err);
}

/// Your own terminal on the session: `prw attach` in a pty.
fn attach(w: &World) -> Box<dyn Child + Send + Sync> {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();
    let from = w.s.command(Path::new(PRW));
    let mut command = CommandBuilder::new(PRW);
    command.args(["attach", REVIEW]);
    for (key, value) in from.get_envs() {
        match value {
            Some(value) => command.env(key, value),
            None => command.env_remove(key),
        }
    }
    let mut child = pair.slave.spawn_command(command).unwrap();
    // the screen is drawn to a reader nobody looks at, but someone must read it
    let mut reader = pair.master.try_clone_reader().unwrap();
    let drawn = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let keep = drawn.clone();
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        while let Ok(n @ 1..) = reader.read(&mut chunk) {
            keep.lock().unwrap().extend_from_slice(&chunk[..n]);
        }
    });
    std::mem::forget(pair.master);
    let attached = || w.session(REVIEW).is_some_and(|one| one["attached"] == true);
    assert!(
        wait(attached),
        "attached: {:?} {}",
        child.try_wait(),
        String::from_utf8_lossy(&drawn.lock().unwrap())
    );
    child
}

#[test]
fn a_private_review_with_nothing_left_to_answer_closes_its_session() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote.head);
    let head = remote.head.clone();

    // no fix session takes the place a review gives back
    check(&w, 0);
    assert_eq!(
        prw(&w, at(0), &["switch", "orders#167", "auto_fix", "off"]).code,
        0
    );

    // a clean pass: its session is gone within a minute, with its reason in the action log
    pass(&w, &head, 0, json!([]));
    assert!(alive(&w), "the pass ended, the check has not run yet");
    check(&w, 1);
    assert!(gone(&w), "a clean pass gives its place back");
    assert!(
        actions(&w).contains("closed: nothing to answer"),
        "{}",
        actions(&w)
    );

    // two findings: open at 29 minutes; the last mark on the card closes it at once
    pass(
        &w,
        &head,
        5,
        json!([finding("Rename it", ""), finding("Drop it", "")]),
    );
    stop(&w, 5);
    check(&w, 34);
    assert!(alive(&w), "open at 29 minutes");
    let server = serve(&w, 35);
    mark(&server, "orders-167-f1");
    assert!(alive(&w), "one finding is still open");
    mark(&server, "orders-167-f2");
    server.stop();
    assert!(gone(&w), "the last mark closes it at once");

    // a finding left open: a later message of your session starts the time again, then it closes
    pass(&w, &head, 40, json!([finding("Check it", "")]));
    stop(&w, 40);
    *w.now.borrow_mut() = at(60).into();
    let tool = r#"{"tool_name": "Bash", "tool_input": {"command": "ls"}}"#;
    assert_eq!(w.event("closes", REVIEW, "tool", tool).code, 0);
    stop(&w, 61);
    check(&w, 85);
    assert!(alive(&w), "24 minutes after the last message");
    check(&w, 92);
    assert!(gone(&w), "closed at stay_open_minutes");

    // an open terminal holds it, however long
    pass(
        &w,
        &head,
        100,
        json!([finding("Check it", "orders-167-f3")]),
    );
    stop(&w, 100);
    let mut terminal = attach(&w);
    check(&w, 200);
    assert!(alive(&w), "its terminal is open");
    terminal.kill().unwrap();
    assert!(
        wait(|| w.session(REVIEW).is_none_or(|one| one["attached"] == false)),
        "detached"
    );
    check(&w, 201);
    assert!(gone(&w), "the terminal closed, the time is up");
    assert!(
        actions(&w).contains("closed: idle too long"),
        "{}",
        actions(&w)
    );
}

/// A check moved the PR to Fixing while the private review ran: self-end still loads the findings file.
#[test]
fn a_private_review_ends_when_its_pr_moved_to_fixing_meanwhile() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote.head);
    check(&w, 0);
    let server = serve(&w, 0);
    press(&server);
    server.stop();
    let run = |word: &str, extra: &[&str]| {
        let mut all = vec!["review", word, "orders", "167"];
        all.extend(extra);
        *w.now.borrow_mut() = at(0).into();
        w.run(&[("PR_WATCH_BACKGROUND", REVIEW)], "", &all)
    };
    let start = run("self-start", &[]);
    assert_eq!(start.code, 0, "{}", start.err);
    let file = start
        .out
        .lines()
        .find_map(|line| line.strip_prefix("findings file: "))
        .unwrap()
        .to_string();
    let text = json!({"head": remote.head, "summary": "done", "findings": [finding("Rename it", "")], "fixed": []});
    std::fs::write(&file, text.to_string()).unwrap();

    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let moved = db
        .execute(
            "UPDATE states SET state = 'fixing', owner_job = 'fix-ORD-5-orders-167' WHERE tbl = 'pr' AND key = 'orders#167'",
            [],
        )
        .unwrap();
    assert_eq!(moved, 1, "the PR's row");
    drop(db);

    let end = run("self-end", &["--file", &file]);
    assert_eq!(end.code, 0, "{}", end.err);
    assert!(end.out.contains("1 open finding"), "{}", end.out);
}

/// `self-end` ends the pass as `end-pass` does, whatever its session does after: the pass is Ended, the card leaves
/// Reviewing, and the next check queues nothing for that head.
#[test]
fn a_private_review_pass_ends_with_self_end_while_its_session_is_open() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote.head);
    pass(&w, &remote.head, 0, json!([finding("Rename it", "")]));
    assert!(alive(&w), "the session is still open");

    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let state: String = db
        .query_row(
            "SELECT state FROM states WHERE tbl = 'pass' AND key = 'orders#167'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(state, "ended");

    let server = serve(&w, 1);
    let status = server.api("GET", "/api/status", &json!({})).json();
    server.stop();
    assert!(status["myPrs"][0]["background"].is_null(), "{status}");

    check(&w, 2);
    let queued: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM states WHERE tbl = 'pass' AND key = 'orders#167' AND state = 'queued'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(queued, 0, "the pass does not start again for this head");
    assert!(alive(&w), "the session stays as it is");
}

/// A finding settled as agreed before a pass, and not found by that pass, is fixed: the pass ends with none open.
#[test]
fn a_later_pass_that_finds_nothing_closes_an_agreed_finding() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote.head);
    pass(&w, &remote.head, 0, json!([finding("Rename it", "")]));

    let settle = |min: i64| {
        *w.now.borrow_mut() = at(min).into();
        w.run(
            &[("PR_WATCH_BACKGROUND", REVIEW)],
            "",
            &[
                "review",
                "settle",
                "orders",
                "167",
                "orders-167-f1",
                "agreed",
                "fix the description",
            ],
        )
    };
    let settled = settle(1);
    assert_eq!(settled.code, 0, "{}{}", settled.out, settled.err);

    pass(&w, &remote.head, 5, json!([]));
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let state: String = db
        .query_row(
            "SELECT state FROM states WHERE tbl = 'item' AND key LIKE '%orders-167-f1'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(state, "done");
}

fn wrong_lines(w: &World) -> Vec<String> {
    std::fs::read_to_string(w.s.state().join("wrong-findings.log"))
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.contains("\"how\":\"seed\""))
        .map(String::from)
        .collect()
}

/// A finding the review drops as "not a problem" is a wrong one: one line with its text, the PR and the head. A finding
/// that stands adds none, and a verdict refused a second time adds none.
#[test]
fn a_finding_that_ends_wrong_adds_one_line_and_one_that_stands_adds_none() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote.head);
    pass(
        &w,
        &remote.head,
        0,
        json!([finding("Rename it", ""), finding("Split it", "")]),
    );
    assert!(
        wrong_lines(&w).is_empty(),
        "a finding that stands adds none"
    );

    let settle = |id: &str, word: &str| {
        w.run(
            &[("PR_WATCH_BACKGROUND", REVIEW)],
            "",
            &["review", "settle", "orders", "167", id, word, "it is fine"],
        )
    };
    assert_eq!(settle("orders-167-f1", "not a problem").code, 0);
    assert_ne!(settle("orders-167-f1", "not a problem").code, 0);
    let lines = wrong_lines(&w);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let line: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(line["pr"], "orders#167");
    assert_eq!(line["head"], remote.head);
    assert!(line["finding"].as_str().unwrap().contains("Rename it"));
    assert_eq!(line["how"], "not a problem");
}
