//! The world of the loop tests: the page served at a fixed time, the log and error readers, a GitHub that is slow or fails.
#![allow(dead_code)]
use std::path::PathBuf;

use serde_json::{json, Value};
use testkit::Sandbox;

use super::ghworld::{answer, node, world_for};
use super::server::Server;

pub const INSIDE: &str = "2026-11-02T10:00:00Z";
pub const CONFIG: &str =
    r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 60}"#;

pub fn lines(path: PathBuf) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
}

pub fn log(s: &Sandbox, name: &str) -> Vec<String> {
    lines(s.state().join("logs").join(format!("{name}.log")))
}

pub fn serve(s: &Sandbox, extra: &[(&str, &str)]) -> Server {
    let notified = s.home().join("notified.log");
    let mut env = vec![
        ("PRW_NOW", INSIDE),
        ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ("PRW_NOTIFY_LOG", notified.to_str().unwrap()),
    ];
    env.extend_from_slice(extra);
    Server::start(s, &env)
}

pub fn get(server: &Server, path: &str) -> Value {
    server.api("GET", path, &json!({})).json()
}

pub fn pause(s: &Sandbox) {
    let down = json!({"answers": [{"args": [], "stderr": "error connecting to api.github.com", "code": 1}]});
    s.world(&down.to_string());
}

/// The fake gh's world of one PR of orders; the list of open PRs answers after `slow_ms`, the PR itself fails with `bad`.
pub fn world(slow_ms: u64, bad: Option<&str>) -> String {
    let mut list = answer(
        &["api", "repos/acme/orders/pulls?state=open&per_page=100"],
        &[],
        "167\n".into(),
    );
    list["sleep_ms"] = json!(slow_ms);
    let pr = node(167, "me", "ORD-5 Add the thing", json!({}));
    let mut read = answer(
        &["api", "graphql"],
        &["name=orders"],
        world_for(&[(167, pr)]).to_string(),
    );
    if let Some(why) = bad {
        read =
            json!({"args": ["api", "graphql"], "has": ["name=orders"], "stderr": why, "code": 1});
    }
    json!({"answers": [list, read]}).to_string()
}

/// The open errors as `prw errors --json` gives them.
pub fn open_errors(s: &Sandbox) -> Vec<Value> {
    let run = s.prw(&["errors", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    run.json()["errors"].as_array().unwrap().clone()
}

pub fn check_once(s: &Sandbox) {
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}
