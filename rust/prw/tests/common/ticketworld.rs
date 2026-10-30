//! The tickets' world the end-to-end tests share: a Jira that answers each check with the same pages, a sandbox that
//! reads it, GitHub's open and merged PRs of yours, and the kept step and the tab's row of a ticket.
#![allow(dead_code)]
use serde_json::{json, Value};
use testkit::FakeJira;

use super::ghworld::{node, open_prs};
use super::jiraworld::{base, issue, page, start, SEARCH};
use super::World;

pub const CHECKS: usize = 4;
pub const T0: &str = "2026-11-02T09:00:00Z";
pub const MOVES: &str = r#"{"start": {"status": "—", "how": "auto"}, "pr": {"status": "—", "how": "auto"},
    "merge": {"status": "—", "how": "auto"}, "story": {"status": "—", "how": "ask"}}"#;

/// A Jira that answers `checks` checks with the same two pages: your tickets, and the family's.
pub fn jira_of(mine: &[Value]) -> FakeJira {
    let mut routes = base(mine);
    for _ in 0..CHECKS {
        routes.extend([(SEARCH.into(), page(mine)), (SEARCH.into(), page(&[]))]);
    }
    start(&routes)
}

pub fn world(jira: &FakeJira) -> World {
    world_of(jira, &[("acme/orders", "orders")])
}

/// The same with these watched repos, (full name, name).
pub fn world_of(jira: &FakeJira, repos: &[(&str, &str)]) -> World {
    let repos: Vec<Value> = repos
        .iter()
        .map(|(repo, name)| json!({"repo": repo, "name": name}))
        .collect();
    let moves: Value = serde_json::from_str(MOVES).unwrap();
    let w = World::new(
        &json!({"jira_site": jira.url, "me": "me", "check_interval": 0,
            "repos": repos, "tickets": {"jira_moves": moves}})
        .to_string(),
    );
    w.s.jira_login();
    *w.now.borrow_mut() = T0.into();
    w
}

pub fn sub(key: &str, status: (&str, &str), parent: &str) -> Value {
    let mut one = issue(
        key,
        &format!("Part {key}"),
        "Sub-task",
        status,
        Some("active"),
    );
    one["fields"]["parent"] = json!({"key": parent, "fields": {"summary": "The story"}});
    one
}

/// GitHub's world: these PRs of yours are open or merged, each named for its ticket.
pub fn github(w: &World, prs: &[(u32, &str, &str)]) {
    let nodes: Vec<(u32, Value)> = prs
        .iter()
        .map(|(number, ticket, state)| {
            let ended = *state != "open";
            let extra = json!({"merged": *state == "merged", "closed": ended});
            (
                *number,
                node(*number, "me", &format!("{ticket} Do the thing"), extra),
            )
        })
        .collect();
    open_prs(&w.s, &nodes);
}

pub fn check(w: &World, now: &str) -> Value {
    *w.now.borrow_mut() = now.into();
    let run = w.run(&[], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    run.json()
}

pub fn kept(w: &World, key: &str) -> Value {
    let run = w.run(&[], "", &["state", "list", "step", "--json"]);
    run.json()["states"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["key"] == key)
        .cloned()
        .unwrap_or(Value::Null)
}

pub fn row(w: &World, key: &str) -> Value {
    let tab = w.run(&[], "", &["tickets", "--json"]).json();
    tab["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["rows"].as_array().unwrap().iter())
        .flat_map(|one| {
            std::iter::once(one).chain(one["subtasks"].as_array().into_iter().flatten())
        })
        .find(|one| one["key"] == key)
        .cloned()
        .unwrap_or_else(|| panic!("{key} is on the tab: {tab:#}"))
}
