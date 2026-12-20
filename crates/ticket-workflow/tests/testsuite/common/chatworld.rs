#![allow(dead_code)]
use serde_json::{json, Value};
use testkit::FakeJira;

use super::jiraworld::{base, issue, page, start, SEARCH};
use super::server::Server;
use super::ticketworld::CHECKS;
use super::{tag_env, World};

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

pub fn open(server: &Server, _spec: &str, args: &Value) -> String {
    let opened = server
        .chat_press(&prw_answers::chat::ChatPress::Open { args: args.clone() })
        .json();
    assert_eq!(opened["ok"], true, "{opened}");
    opened["chat"]["id"].as_str().expect("an id").to_string()
}

pub fn open_started(server: &Server, spec: &str, args: &Value) -> String {
    let id = open(server, spec, args);
    let started = server
        .chat_press(&prw_answers::chat::ChatPress::Send {
            id: id.clone(),
            send: prw_answers::chat::ChatSend {
                start: true,
                ..Default::default()
            },
        })
        .json();
    assert_eq!(started["ok"], true, "{started}");
    id
}

pub fn starts(server: &Server, id: &str) {
    assert!(
        super::wait(|| chat(server, id)["chat"]["state"] == "started"),
        "your message starts its session"
    );
}

pub fn chat(server: &Server, id: &str) -> Value {
    server
        .api("GET", &format!("/api/chat?id={id}&since=0"), &json!({}))
        .json()
}

pub fn thread(server: &Server, id: &str) -> Vec<Value> {
    chat(server, id)["messages"]
        .as_array()
        .expect("messages")
        .clone()
}

pub fn of_kind(server: &Server, id: &str, kind: &str) -> Vec<Value> {
    thread(server, id)
        .into_iter()
        .filter(|one| one["kind"] == kind)
        .collect()
}

pub fn get(server: &Server, path: &str) -> Value {
    server.api("GET", path, &json!({})).json()
}

pub fn jira_with_create(mine: &[Value]) -> FakeJira {
    jira_with_create_and(mine, &[])
}

pub fn jira_with_create_and(mine: &[Value], first: &[(&str, &str)]) -> FakeJira {
    let mut routes: Vec<(String, String)> = first
        .iter()
        .map(|(key, body)| (key.to_string(), body.to_string()))
        .collect();
    routes.extend(base(mine));
    for _ in 0..CHECKS {
        routes.extend([(SEARCH.into(), page(mine)), (SEARCH.into(), page(&[]))]);
    }
    let sibling = json!({"key": "PRJ-2121", "fields": {"summary": "Add the gift flag to orders", "labels": ["team-alpha"],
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

pub fn story(key: &str, title: &str) -> Value {
    issue(key, title, "Story", ("To Do", "new"), Some("active"))
}
