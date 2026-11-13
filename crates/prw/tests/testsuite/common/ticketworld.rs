//! The tickets' world the end-to-end tests share: a Jira that answers each check with the same pages, a sandbox that
//! reads it, GitHub's open and merged PRs of yours, and the kept step and the tab's row of a ticket.
#![allow(dead_code)]
use serde_json::{json, Value};
use testkit::{FakeJira, Run};

use super::ghworld::{answer, node, open_prs_with};
use super::gitworld;
use super::jiraworld::{base, issue, page, start, SEARCH};
use super::server::Server;
use super::{tag_env, World};

pub const CHECKS: usize = 4;
pub const T0: &str = "2026-11-02T09:00:00Z";
pub const MOVES: &str = r#"{"start": {"status": "—", "how": "auto"}, "pr": {"status": "—", "how": "auto"},
    "merge": {"status": "—", "how": "auto"}, "story": {"status": "—", "how": "ask"},
    "hand": {"status": "—", "how": "auto"}}"#;

/// A Jira that answers `checks` checks with the same two pages: your tickets, and the family's.
pub fn jira_of(mine: &[Value]) -> FakeJira {
    jira_with(mine, &[])
}

/// `jira_of`, and these routes too.
pub fn jira_with(mine: &[Value], more: &[(&str, &str)]) -> FakeJira {
    let mut routes = base(mine);
    routes.extend(more.iter().map(|(a, b)| (a.to_string(), b.to_string())));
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
    github_with(w, prs, &json!({}));
}

/// `github`, with these fields added to each PR.
pub fn github_with(w: &World, prs: &[(u32, &str, &str)], more: &Value) {
    let nodes: Vec<(u32, Value)> = prs
        .iter()
        .map(|(number, ticket, state)| {
            let ended = *state != "open";
            let mut extra = json!({"merged": *state == "merged", "closed": ended});
            for (name, value) in more.as_object().expect("more") {
                extra[name] = value.clone();
            }
            (
                *number,
                node(*number, "me", &format!("{ticket} Do the thing"), extra),
            )
        })
        .collect();
    // no branch on origin names any ticket
    let none = answer(
        &["api", "graphql"],
        &["refPrefix"],
        json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
    );
    open_prs_with(&w.s, &nodes, vec![none]);
}

pub fn check(w: &World, now: &str) -> Value {
    *w.now.borrow_mut() = now.into();
    let run = w.run(&[], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    run.json()
}

/// A check whose sessions (started or resumed) log under `tag`.
pub fn check_with(w: &World, now: &str, tag: &str) -> Value {
    *w.now.borrow_mut() = now.into();
    let (args, log) = (w.log(&format!("{tag}-args")), w.log(tag));
    let run = w.run(&tag_env(&args, &log), "", &["check", "--once", "--json"]);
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
    row_in(&tab, key)
}

/// The row of `key` in a tab's answer.
pub fn row_in(tab: &Value, key: &str) -> Value {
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

/// A story of yours that is not started.
pub fn ticket(key: &str, title: &str) -> Value {
    issue(key, title, "Story", ("To Do", "new"), Some("active"))
}

/// A sandbox with two watched repos (only orders has a remote), the tickets read.
pub fn setup(tickets: &[Value]) -> (World, FakeJira) {
    let (w, jira, _remote) = setup_with_remote(tickets);
    (w, jira)
}

/// `setup`, and the remote of orders it made.
pub fn setup_with_remote(tickets: &[Value]) -> (World, FakeJira, gitworld::Remote) {
    let jira = jira_of(tickets);
    let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
    let remote = gitworld::remote(&w.s);
    check(&w, T0);
    (w, jira, remote)
}

/// `setup`, then these `tickets` settings (switches and numbers) and these working hours (none: always working) are
/// saved: the first read of Jira starts nothing.
pub fn setup_with(tickets: &[Value], settings: Value, hours: Option<Value>) -> (World, FakeJira) {
    let (w, jira) = setup(tickets);
    save_tickets(&w, &jira, settings, hours);
    (w, jira)
}

/// These `tickets` settings and working hours saved again, as the Settings screen would.
pub fn save_tickets(w: &World, jira: &FakeJira, settings: Value, hours: Option<Value>) {
    let repos = [("acme/ops", "ops"), ("acme/orders", "orders")];
    let mut block = settings;
    block["jira_moves"] = serde_json::from_str(MOVES).unwrap();
    let mut config = json!({"jira_site": jira.url, "me": "me", "check_interval": 0, "tickets": block,
        "repos": repos.iter().map(|(repo, name)| json!({"repo": repo, "name": name})).collect::<Vec<_>>()});
    if let Some(hours) = hours {
        config["working_hours"] = hours;
    }
    w.s.config(&config.to_string());
}

/// The prompts the programs started under `tag` were given that hold `needle`.
pub fn sent(w: &World, tag: &str, needle: &str) -> Vec<String> {
    let text = std::fs::read_to_string(w.log(&format!("{tag}-args"))).unwrap_or_default();
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|one| one["args"].as_array()?.last()?.as_str().map(String::from))
        .filter(|prompt| prompt.contains(needle))
        .collect()
}

/// A server whose sessions log under `tag`.
pub fn serve(w: &World, tag: &str) -> Server {
    let (args, log) = (w.log(&format!("{tag}-args")), w.log(tag));
    Server::start(&w.s, &tag_env(&args, &log))
}

pub fn post(server: &Server, path: &str, body: &Value) -> Value {
    server.api("POST", path, body).json()
}

/// `prw <words>` as the session `id` runs it, a program it starts logging under `tag`.
pub fn say(w: &World, (id, tag): (&str, &str), words: &[&str]) -> Run {
    let (args, log) = (w.log(&format!("{tag}-args")), w.log(tag));
    let [a, b, c] = tag_env(&args, &log);
    w.run(&[("PR_WATCH_BACKGROUND", id), a, b, c], "", words)
}

pub fn stage(w: &World, key: &str) -> Value {
    row(w, key)["stage"].clone()
}

/// The first prompt of the `start`th launch under `tag`.
pub fn prompt(w: &World, tag: &str, start: usize) -> String {
    let launched = w.launches(tag, start + 1).remove(start);
    launched["args"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .as_str()
        .unwrap()
        .to_string()
}
