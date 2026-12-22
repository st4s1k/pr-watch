#![allow(dead_code)]
use super::session_id;
use prw_core::session::Kind;
use serde_json::{json, Value};
use testkit::Run;

use super::ghworld::{answer, node, open_list, user, world_for};
use super::gitworld::{remote, Remote, BRANCH, TITLE};
use super::server::Server;
use super::{tag_env, wait, World};

pub const T0: &str = "2026-11-02T10:00:00Z";
pub const T1: &str = "2026-11-02T10:01:00Z";
pub const T2: &str = "2026-11-02T10:02:00Z";
pub const T3: &str = "2026-11-02T10:03:00Z";
pub const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}}"#;
pub fn review_id() -> &'static str {
    session_id(Kind::Review, "ORD-5", "orders", "167")
}

pub fn github(w: &World, head: &str, title: &str) {
    github_with(w, head, title, &json!({}));
}

pub fn github_with(w: &World, head: &str, title: &str, more: &Value) {
    let mut fields = json!({"headRefOid": head, "headRefName": BRANCH});
    for (name, value) in more.as_object().expect("more") {
        fields[name] = value.clone();
    }
    w.s.world(
        &json!({"answers": [
            user("me"),
            open_list("acme/orders", &[167]),
            answer(&["api", "graphql"], &["name=orders"], &world_for(&[(167, node(167, "me", title, &fields))]).to_string()),
        ]})
        .to_string(),
    );
}

pub fn prw(w: &World, now: &str, words: &[&str]) -> Run {
    *w.now.borrow_mut() = now.into();
    let (args, log) = (w.log("pb-args"), w.log("pb"));
    let mut env = tag_env(&args, &log).to_vec();
    env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
    w.run(&env, "", words)
}

pub fn session(w: &World, words: &[&str]) -> Run {
    w.run(&[("PR_WATCH_BACKGROUND", review_id())], "", words)
}

pub fn check(w: &World, now: &str) {
    let run = prw(w, now, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

pub fn serve(w: &World, now: &str) -> Server {
    let (args, log) = (w.log("pb-args"), w.log("pb"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    Server::start(&w.s, &env)
}

pub fn card(w: &World, now: &str) -> Value {
    let server = serve(w, now);
    let found = server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone();
    server.stop();
    found
}

pub fn begin(w: &World, now: &str) -> (String, String) {
    let server = serve(w, now);
    let said = server.review_now(Server::pr("orders", 167), false).json();
    assert_eq!(said["ok"], true, "{said}");
    server.stop();
    self_started(w)
}

pub fn begin_by_itself(w: &World, now: &str) -> (String, String) {
    w.your_prs_are_reviewed_by_themselves();
    check(w, now);
    assert!(
        wait(|| w.state_of(review_id()) == "working"),
        "the check starts the review: {}",
        w.state_of(review_id())
    );
    self_started(w)
}

fn self_started(w: &World) -> (String, String) {
    let start = session(w, &["review", "self-start", "orders", "167"]);
    assert_eq!(start.code, 0, "{}", start.err);
    let file = start
        .out
        .lines()
        .find_map(|line| line.strip_prefix("findings file: "))
        .unwrap()
        .to_string();
    (start.out, file)
}

pub fn finish(w: &World, file: &str, head: &str, more: &Value) -> Run {
    let mut text = json!({"head": head, "summary": "done", "findings": []});
    for (name, value) in more.as_object().expect("more") {
        text[name] = value.clone();
    }
    std::fs::write(file, text.to_string()).unwrap();
    session(w, &["review", "self-end", "orders", "167", "--file", file])
}

pub fn session_ends(w: &World) {
    w.s.prw(&["send", review_id(), "quit"]);
    assert!(wait(|| w.sessions().is_empty()), "the host ended");
}

pub fn finding(title: &str, extra: &Value) -> Value {
    let mut one = json!({"file": "b.txt", "line": 1, "title": title, "problem": "The name lies.",
        "fix": "let total = 1;", "severity": "critical"});
    for (name, value) in extra.as_object().expect("extra") {
        one[name] = value.clone();
    }
    one
}

pub fn world() -> (World, Remote) {
    world_on(CONFIG)
}

pub fn world_on(config: &str) -> (World, Remote) {
    let w = World::new(config);
    let remote = remote(&w.s);
    github(&w, &remote.head, TITLE);
    check(&w, T0);
    (w, remote)
}
