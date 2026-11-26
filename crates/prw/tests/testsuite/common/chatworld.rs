//! What the chat tests share: a server whose clock is fixed, chats opened and read as the page does, and a Jira that
//! answers the create screen of PRJ's Sub-task and Task types.
#![allow(dead_code)]
use serde_json::{json, Value};
use testkit::FakeJira;

use super::jiraworld::{base, issue, page, start, SEARCH};
use super::server::Server;
use super::ticketworld::{post, CHECKS};
use super::{tag_env, World};

/// A server whose sessions log under `tag` and whose clock stands at `now`.
pub fn serve_at(w: &World, tag: &str, now: &str) -> Server {
    serve_with(w, tag, now, &[])
}

pub fn serve_with(w: &World, tag: &str, now: &str, more: &[(&str, &str)]) -> Server {
    let (args, log) = (w.log(&format!("{tag}-args")), w.log(tag));
    let mut env = tag_env(&args, &log).to_vec();
    env.push(("PRW_NOW", now));
    env.extend_from_slice(more);
    Server::start(&w.s, &env)
}

/// The chat of `spec` with `args`, opened on the page's address: its id.
pub fn open(server: &Server, spec: &str, args: Value) -> String {
    let opened = post(
        server,
        "/api/chat/open",
        &json!({"spec": spec, "args": args}),
    );
    assert_eq!(opened["ok"], true, "{opened}");
    opened["chat"]["id"].as_str().expect("an id").to_string()
}

/// The chat of `spec` with `args`, opened and its session started the way the page does: by `start`.
pub fn open_started(server: &Server, spec: &str, args: Value) -> String {
    let id = open(server, spec, args);
    let started = post(server, "/api/chat/send", &json!({"id": id, "start": true}));
    assert_eq!(started["ok"], true, "{started}");
    id
}

/// `GET /api/chat?id=`: the page's whole answer.
pub fn chat(server: &Server, id: &str) -> Value {
    server
        .api("GET", &format!("/api/chat?id={id}&since=0"), &json!({}))
        .json()
}

/// The thread of chat `id`.
pub fn thread(server: &Server, id: &str) -> Vec<Value> {
    chat(server, id)["messages"]
        .as_array()
        .expect("messages")
        .clone()
}

/// The thread's messages of this kind.
pub fn of_kind(server: &Server, id: &str, kind: &str) -> Vec<Value> {
    thread(server, id)
        .into_iter()
        .filter(|one| one["kind"] == kind)
        .collect()
}

/// `GET path` as the page does.
pub fn get(server: &Server, path: &str) -> Value {
    server.api("GET", path, &json!({})).json()
}

/// A story of yours in project PRJ, its create screen, and a sibling that carries the label "team-alpha". The check reads
/// it `CHECKS` times; every other route answers once and then repeats.
pub fn jira_with_create(mine: &[Value]) -> FakeJira {
    jira_with_create_and(mine, &[])
}

/// `jira_with_create`, with `first` routes put before the others: a route listed again answers next.
pub fn jira_with_create_and(mine: &[Value], first: &[(&str, &str)]) -> FakeJira {
    let mut routes: Vec<(String, String)> = first
        .iter()
        .map(|(key, body)| (key.to_string(), body.to_string()))
        .collect();
    routes.extend(base(mine));
    for _ in 0..CHECKS {
        routes.extend([(SEARCH.into(), page(mine)), (SEARCH.into(), page(&[]))]);
    }
    let sibling = json!({"key": "PRJ-2121", "fields": {"summary": "Add the void flag to orders", "labels": ["team-alpha"],
        "updated": "2026-11-01T10:00:00.000+0000", "assignee": {"accountId": "me-id"},
        "description": {"type": "doc", "version": 1, "content": [{"type": "paragraph",
            "content": [{"type": "text", "text": "The old words."}]}]}}});
    let other = json!({"key": "PRJ-2122", "fields": {"summary": "Another story", "labels": [],
        "updated": "2026-11-01T10:00:00.000+0000", "assignee": {"accountId": "someone-else"}}});
    let types = json!({"issueTypes": [{"id": "10001", "name": "Task", "subtask": false},
        {"id": "10002", "name": "Sub-task", "subtask": true}]});
    let screen = json!({"fields": [
        {"fieldId": "labels", "name": "Labels", "required": false, "schema": {"type": "array", "items": "string"}},
        {"fieldId": "assignee", "name": "Assignee", "required": false, "schema": {"type": "user"}},
        {"fieldId": "customfield_10300", "name": "Team", "required": true, "hasDefaultValue": false,
            "schema": {"type": "option"}, "allowedValues": [{"id": "1", "value": "Orders"}, {"id": "2", "value": "Ops"}]}]});
    let flat = json!({"fields": [
        {"fieldId": "labels", "name": "Labels", "required": false, "schema": {"type": "array", "items": "string"}},
        {"fieldId": "assignee", "name": "Assignee", "required": false, "schema": {"type": "user"}}]});
    let more: Vec<(&str, String)> = vec![
        ("GET /rest/api/3/issue/PRJ-2121", sibling.to_string()),
        ("GET /rest/api/3/issue/PRJ-2122", other.to_string()),
        (
            "GET /rest/api/3/issue/createmeta/PRJ/issuetypes",
            types.to_string(),
        ),
        (
            "GET /rest/api/3/issue/createmeta/PRJ/issuetypes/10002",
            flat.to_string(),
        ),
        (
            "GET /rest/api/3/issue/createmeta/PRJ/issuetypes/10001",
            screen.to_string(),
        ),
        (
            "POST /rest/api/3/issue",
            json!({"key": "PRJ-2300"}).to_string(),
        ),
        ("PUT /rest/api/3/issue/PRJ-2121", String::new()),
        (
            "GET /rest/api/3/issueLinkType",
            json!({"issueLinkTypes": [{"name": "Blocks",
            "inward": "is blocked by", "outward": "blocks"}]})
            .to_string(),
        ),
        ("POST /rest/api/3/issueLink", String::new()),
    ];
    routes.extend(more.into_iter().map(|(key, body)| (key.to_string(), body)));
    start(&routes)
}

/// Your story of the sprint.
pub fn story(key: &str, title: &str) -> Value {
    issue(key, title, "Story", ("To Do", "new"), Some("active"))
}
