//! Parity check, part 2 (dev/specs/rust-parity.md): the unsure lines of the tickets group, settled by running prw.
//! This file: the Ticket chat and the answers to a ticket's question (lines 452, 506, 508).
use crate::common;

use common::chatworld::{open, serve_at};
use common::jiraworld::issue;
use common::server::Server;
use common::ticketworld::{
    check, jira_of, post, row, say, setup, stage, sub, ticket, world_of, T0,
};
use common::{gitworld, wait, World};
use serde_json::{json, Value};
use testkit::FakeJira;

const SESSION: &str = "API-5121-orders-plan";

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
    assert_eq!(std::fs::read_to_string(&file).unwrap(), long.trim());
    // the message names the file instead of carrying the answer
    assert!(
        wait(|| screen(&w, SESSION).contains("answer.md")),
        "the session is not told where it is: {}",
        screen(&w, SESSION)
    );
    server.stop();
}

/// A story started, its session (named) asking under its subtask API-2's key.
fn story_asking() -> (World, Server, String) {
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
    (w, server, name)
}

#[test]
fn a_story_session_asks_under_a_subtasks_key_and_the_story_row_shows_it() {
    let (w, server, _session) = story_asking();
    assert_eq!(
        row(&w, "API-1")["stage"]["asks"],
        "Which flag name?",
        "the story's card shows the question its session asked under the subtask's key"
    );
    server.stop();
}

#[test]
fn the_story_card_lists_that_question_under_the_subtasks_key_and_the_answer_reaches_the_story_session(
) {
    let (w, server, session) = story_asking();
    let asked = &row(&w, "API-1")["card"]["questions"][0];
    assert_eq!(asked["key"], "API-2", "the card lists {asked}");
    let sent = post(
        &server,
        "/api/tickets/answer",
        &json!({"key": "API-2", "text": "Call it voidFlag"}),
    );
    assert_eq!(sent["ok"], true, "{sent}");
    assert!(
        wait(|| screen(&w, &session).contains("Call it voidFlag")),
        "the story's session never heard it; its screen: {}",
        screen(&w, &session)
    );
    server.stop();
}
