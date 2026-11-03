//! Parity check, part 2, tickets: where a story's PRs stand and its map (line 539) and the key put under "Waiting on"
//! for the session whose ask for a ticket was made (line 544).
use crate::common;

use common::chatworld::{get, jira_with_create, serve_at, story};
use common::jiraworld::issue;
use common::ticketworld::{check, github, jira_of, post, row, say, sub, world, world_of, T0};
use common::{wait, World};
use serde_json::json;
use testkit::FakeJira;

fn family() -> [serde_json::Value; 3] {
    [
        issue(
            "API-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
        sub("API-2", ("Done", "done"), "API-1"),
        sub("API-3", ("In Progress", "indeterminate"), "API-1"),
    ]
}

#[test]
#[ignore = "gap, item rust-parity-story-row: a story row has no stage line"]
fn a_storys_row_says_where_its_subtasks_prs_stand() {
    let jira = jira_of(&family());
    let w = world(&jira);
    github(&w, &[(167, "API-2", "merged"), (168, "API-3", "open")]);
    check(&w, "2026-11-02T09:01:00Z");
    let stage = row(&w, "API-1")["stage"].clone();
    assert!(
        stage["text"]
            .as_str()
            .unwrap_or("")
            .starts_with("PRs open · 1 of 2 merged"),
        "the story's row says {stage}"
    );
}

#[test]
#[ignore = "gap, item rust-parity-story-row: /api/map?ticket=<story> answers Nothing is kept"]
fn the_map_of_a_story_lists_its_subtasks_with_their_steps() {
    let jira = jira_of(&family());
    let w = world(&jira);
    check(&w, T0);
    let moved = w.run(
        &[],
        "",
        &[
            "state",
            "move",
            "step",
            "API-3",
            "plan",
            "--by",
            "session:t",
        ],
    );
    assert_eq!(moved.code, 0, "{}", moved.err);
    let server = serve_at(&w, "t", T0);
    let map = get(&server, "/api/map?ticket=API-1");
    let keys: Vec<&str> = map["subtasks"]
        .as_array()
        .map(|all| all.iter().filter_map(|one| one["key"].as_str()).collect())
        .unwrap_or_default();
    assert_eq!(keys, ["API-2", "API-3"], "the story's map is {map}");
    server.stop();
}

fn needed_world() -> (World, FakeJira) {
    let mine = [story("API-5121", "Add the void flag to orders")];
    let jira = jira_with_create(&mine);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    let _remote = common::gitworld::remote(&w.s);
    check(&w, T0);
    (w, jira)
}

#[test]
#[ignore = "gap, item rust-parity-needed-told: the session is told only that KEY was created for your ask, not to put it under Waiting on"]
fn a_created_ticket_is_told_to_its_session_with_where_to_put_it_in_the_status_comment() {
    let (w, _jira) = needed_world();
    let server = serve_at(&w, "nt", T0);
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    let session = "plan-API-5121-orders";
    let asked = say(
        &w,
        (session, "nt"),
        &[
            "ticket-needed",
            "API-5121",
            "--what",
            "Add the audit line",
            "--why",
            "Out of scope here",
        ],
    );
    assert_eq!(asked.code, 0, "{}", asked.err);
    let id = asked
        .out
        .split("Its id is ")
        .nth(1)
        .expect("the id")
        .trim_end_matches(['.', '\n'])
        .to_string();
    let opened = post(
        &server,
        "/api/newticket/needed/open",
        &json!({"id": id, "how": "open"}),
    );
    assert_eq!(opened["ok"], true, "{opened}");
    let chat = opened["chat"]["id"].as_str().unwrap().to_string();
    let mine = format!("chat-{chat}");
    assert!(wait(|| w.session(&mine).is_some()), "the chat's session");
    let draft = |words: &[&str]| {
        let mut all = vec!["ticket-draft", chat.as_str()];
        all.extend_from_slice(words);
        let said = say(&w, (&mine, "nt"), &all);
        assert_eq!(said.code, 0, "{}", said.err);
    };
    draft(&[
        "set",
        "type=Sub-task",
        "project=api",
        "parent=API-5121",
        "summary=Add the audit line",
    ]);
    draft(&["body", "# Add the audit line\n\nOne paragraph.\n"]);
    let version = get(&server, &format!("/api/newticket/draft?chat={chat}"))["version"].clone();
    let made = post(
        &server,
        "/api/newticket/create",
        &json!({"chat": chat, "version": version}),
    );
    assert_eq!(made["ok"], true, "{made}");
    let screen = || w.s.prw(&["screen", session]).out;
    assert!(
        wait(|| screen().contains("API-5300")),
        "the session is told the key: {}",
        screen()
    );
    assert!(
        screen().contains("Waiting on"),
        "it is told where to put it, but only: {}",
        screen()
    );
    server.stop();
}
