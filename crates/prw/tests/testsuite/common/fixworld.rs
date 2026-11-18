//! The world of the fix-session tests: PR 167 of yours with threads, a finding told to its fix session, the clock.
#![allow(dead_code)]
use super::session_id;
use prw_core::session::Kind;
use serde_json::{json, Value};

use super::ghworld::{answer, node, world_for};
use super::gitworld::kept;
use super::World;

pub const FIXING: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;
pub const A: &str = "2026-11-02T10:00:00Z";
pub const B: &str = "2026-11-02T10:01:00Z";
pub const LATE: &str = "2026-11-02T10:13:00Z";
pub const STUCK: &str = "2026-11-02T10:30:00Z";
pub fn fix_id() -> &'static str {
    session_id(Kind::Fix, "ORD-5", "orders", "167")
}

pub fn thread(id: &str, by: &str, body: &str) -> Value {
    json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 1,
        "comments": {"nodes": [{"author": {"login": by, "name": by}, "body": body,
            "url": format!("https://github.com/acme/orders/pull/167#{id}"), "createdAt": "2026-11-02T09:00:00Z"}]}})
}

/// GitHub's world: PR 167 of yours with a finding of yours and a comment of a teammate.
pub fn mine_github(w: &World) {
    mine_github_with(
        w,
        vec![
            thread("PRRT_me", "me", "rename it"),
            thread("t-1", "ann", "why?"),
        ],
    );
}

/// GitHub's world: PR 167 of yours with the threads given.
pub fn mine_github_with(w: &World, threads: Vec<Value>) {
    let fields = json!({"reviewThreads": {"nodes": threads}});
    let prs = [(167, node(167, "me", "ORD-5 Add the thing", fields))];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
}

pub fn at(w: &World, now: &str, words: &[&str]) -> testkit::Run {
    *w.now.borrow_mut() = now.into();
    w.run(&[], "", words)
}

pub fn my_card(w: &World, now: &str) -> Value {
    let server = super::server::Server::start(&w.s, &[("PRW_NOW", now)]);
    let found = server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone();
    server.stop();
    found
}

/// A world with the PR checked once, a finding f1 and a fix session told about it.
pub fn told() -> World {
    told_on(mine_github)
}

/// `told()` on the GitHub world that `github` sets up.
pub fn told_on(github: impl Fn(&World)) -> World {
    let w = World::new(FIXING);
    super::auto_on(&w.s, "orders#167");
    github(&w);
    assert_eq!(at(&w, A, &["check", "--once"]).code, 0);
    let job = kept(&w.s, "orders#167")["job"]
        .as_str()
        .unwrap()
        .to_string();
    let found = [
        "state",
        "item",
        "orders#167",
        "f1",
        "found",
        "--by",
        "app",
        "--job",
        &job,
        "--kind",
        "finding",
    ];
    assert_eq!(at(&w, A, &found).code, 0);
    let folder = w.folder("fix");
    w.start(
        "fix",
        "fix",
        &[
            "--repo",
            "orders",
            "--pr",
            "167",
            "--ticket",
            "ORD-5",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    let run = at(&w, B, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    w
}

pub fn told_lines(w: &World) -> usize {
    std::fs::read_to_string(w.log("fix")).map_or(0, |text| text.lines().count())
}

pub fn item_state(w: &World, id: &str) -> String {
    let list = w.s.prw(&["state", "items", "orders#167", "--json"]).json();
    list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["item"] == id)
        .map_or(String::new(), |i| i["state"].as_str().unwrap().into())
}
