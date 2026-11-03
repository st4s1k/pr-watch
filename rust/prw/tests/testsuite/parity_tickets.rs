//! Parity check, part 2 (dev/specs/rust-parity.md): the unsure lines of the tickets group, settled by running prw.
//! This file: the Ticket chat and the answers to a ticket's question (lines 451, 452, 506, 508).
use crate::common;

use common::chatworld::{chat, open, serve_at};
use common::jiraworld::issue;
use common::server::Server;
use common::ticketworld::{
    check, jira_of, post, row, say, setup, stage, sub, ticket, world_of, T0,
};
use common::{gitworld, wait, World};
use serde_json::{json, Value};
use testkit::FakeJira;

const SESSION: &str = "plan-API-5121-orders";

fn screen(w: &World, id: &str) -> String {
    w.s.prw(&["screen", id]).out
}

/// API-5121 started: its plan session runs and has asked a question.
fn asking() -> (World, Server, FakeJira) {
    let (w, jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve_at(&w, "t", T0);
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    assert!(wait(|| w.session(SESSION).is_some()), "the plan session");
    let asked = say(&w, (SESSION, "t"), &["ask", "API-5121", "Which flag name?"]);
    assert_eq!(asked.code, 0, "{}", asked.err);
    (w, server, jira)
}

#[test]
#[ignore = "gap, item rust-parity-ticket-chat-borrow: the Ticket chat has a session of its own (chat-<id>) started on open, borrowed is false"]
fn the_ticket_chat_borrows_the_tickets_session_and_starts_nothing() {
    let (w, server, _jira) = asking();
    let id = open(&server, "Ticket", json!({"key": "API-5121"}));
    let opened = chat(&server, &id);
    let own = format!("chat-{id}");
    let sessions = w.sessions();
    let ids: Vec<Value> = sessions.iter().map(|one| one["id"].clone()).collect();
    assert!(
        opened["chat"]["borrowed"] == true && !ids.contains(&json!(own)),
        "opening the Ticket chat borrows the ticket's session: borrowed={} and the sessions are {ids:?}",
        opened["chat"]["borrowed"],
    );
    server.stop();
}

#[test]
fn typing_in_the_ticket_chat_under_an_open_question_answers_it_as_the_card_does() {
    let (w, server, _jira) = asking();
    let id = open(&server, "Ticket", json!({"key": "API-5121"}));
    let sent = post(
        &server,
        "/api/chat/send",
        &json!({"id": id, "text": "Call it voidFlag"}),
    );
    assert_eq!(sent["ok"], true, "{sent}");
    // the ticket's own session hears it, as an answer to its question, and the row stops asking
    assert!(
        wait(|| screen(&w, SESSION).contains("Call it voidFlag")),
        "the ticket's session never heard it; its screen: {}",
        screen(&w, SESSION)
    );
    assert_eq!(stage(&w, "API-5121")["asks"], Value::Null, "answered");
    server.stop();
}

#[test]
#[ignore = "gap, item rust-parity-question-copies: a long answer goes into the message itself, no answer.md is kept"]
fn a_long_answer_on_the_card_goes_in_a_file_of_the_tickets_folder() {
    let (w, server, _jira) = asking();
    let long = "a long answer ".repeat(200);
    let version = stage(&w, "API-5121")["version"].clone();
    let sent = post(
        &server,
        "/api/tickets/answer",
        &json!({"key": "API-5121", "text": long, "version": version}),
    );
    assert_eq!(sent["ok"], true, "{sent}");
    let file = w.s.state().join("tickets/API-5121/answer.md");
    assert!(
        file.is_file(),
        "{} is not kept: a 2800-character answer goes into the message itself",
        file.display()
    );
    server.stop();
}

#[test]
#[ignore = "gap, item rust-parity-story-row: the story row shows no question asked under a subtask key"]
fn a_story_session_asks_under_a_subtasks_key_and_the_story_row_shows_it() {
    let mine = [
        issue(
            "API-1",
            "The story",
            "Story",
            ("To Do", "new"),
            Some("active"),
        ),
        sub("API-2", ("To Do", "new"), "API-1"),
    ];
    let jira = jira_of(&mine);
    let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
    let _remote = gitworld::remote(&w.s);
    check(&w, T0);
    let server = serve_at(&w, "t", T0);
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-1"}));
    assert_eq!(started["ok"], true, "{started}");
    let session = w
        .sessions()
        .into_iter()
        .find(|one| one["key"] == "API-1")
        .unwrap_or_else(|| panic!("a session on the story: {started}"));
    let name = session["id"].as_str().unwrap().to_string();
    let asked = say(&w, (&name, "t"), &["ask", "API-2", "Which flag name?"]);
    assert_eq!(asked.code, 0, "{}", asked.err);
    assert_eq!(
        row(&w, "API-1")["stage"]["asks"],
        "Which flag name?",
        "the story's card shows the question its session asked under the subtask's key"
    );
    server.stop();
}
