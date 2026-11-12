//! A session the Ticket chat messaged asks back with `chat <id> ask` and its ask stays open; `say` gives the result and
//! closes it; a told session with no open ask, or any other word, is refused with the real rule.
use crate::common;

use common::chatworld::{open_started, serve_at, thread};
use common::ticketworld::{check, post, say, setup, ticket, T0};
use common::{wait, World};
use serde_json::json;

const STORY: &str = "API-5131-orders-plan";
const RULE: &str = "a told session may only ask or say while its ask is open";

/// The lines the fake window of the session under `tag` was typed, those holding `needle`.
fn sent(w: &World, tag: &str, needle: &str) -> Vec<String> {
    std::fs::read_to_string(w.log(tag))
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains(needle))
        .map(String::from)
        .collect()
}

/// The world, its server and the Ticket chat's id; with `tell` the story's session holds an open ask from the chat.
fn told(tag: &str, tell: bool) -> (World, common::server::Server, String) {
    let (w, _jira) = setup(&[ticket("API-5131", "Add the void flag to orders")]);
    let server = serve_at(&w, tag, T0);
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5131"}));
    assert_eq!(started["ok"], true, "{started}");
    let id = open_started(&server, "Ticket", json!({"key": "API-5131"}));
    let mine = format!("{id}-chat");
    assert!(wait(|| w.session(&mine).is_some()), "the chat's session");
    if tell {
        let told = say(
            &w,
            (&mine, tag),
            &["sessions", &id, "tell", "story", "Add it"],
        );
        assert_eq!(told.code, 0, "{}", told.err);
        assert_eq!(w.event(tag, STORY, "stop", "{}").code, 0);
        check(&w, "2026-11-02T09:02:00Z");
        assert!(wait(|| !sent(&w, tag, &format!("chat {id}")).is_empty()));
    }
    (w, server, id)
}

#[test]
fn an_ask_back_keeps_the_ask_open_and_your_answer_goes_to_the_told_session() {
    let (w, server, id) = told("askback", true);
    let ask = say(&w, (STORY, "askback"), &["chat", &id, "ask", "Which Nicu?"]);
    assert_eq!(ask.code, 0, "{}", ask.err);
    let asked: Vec<_> = thread(&server, &id)
        .into_iter()
        .filter(|one| one["kind"] == "ask")
        .collect();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0]["who"], "session");
    assert_eq!(asked[0]["fields"]["from"], STORY);
    let again = say(
        &w,
        (STORY, "askback"),
        &["chat", &id, "ask", "Or the other?"],
    );
    assert_eq!(again.code, 0, "still open: {}", again.err);
    assert_eq!(w.event("askback", STORY, "stop", "{}").code, 0);
    let answer = post(
        &server,
        "/api/chat/send",
        &json!({"id": id, "text": "The second one"}),
    );
    assert_eq!(answer["ok"], true, "{answer}");
    assert!(wait(|| !sent(&w, "askback", "The second one").is_empty()));
    let prompts = sent(&w, "askback", "The second one");
    assert_eq!(prompts.len(), 1, "{prompts:?}");
    for part in [
        format!("[chat {id} · ask 1]"),
        "ask \"<question>\"".to_string(),
        "say \"<result>\"".to_string(),
    ] {
        assert!(prompts[0].contains(&part), "{part}: {}", prompts[0]);
    }
    server.stop();
}

#[test]
fn a_say_after_an_ask_back_closes_the_ask() {
    let (w, server, id) = told("sayclose", true);
    let run = |kind: &str, text: &str| say(&w, (STORY, "sayclose"), &["chat", &id, kind, text]);
    assert_eq!(run("ask", "Which Nicu?").code, 0);
    let said = run("say", "Added.");
    assert_eq!(said.code, 0, "{}", said.err);
    let kept: Vec<_> = thread(&server, &id)
        .into_iter()
        .filter(|one| one["kind"] == "say" && one["fields"]["from"] == STORY)
        .collect();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(run("ask", "One more?").code, 2, "closed");
    server.stop();
}

#[test]
fn a_told_session_is_refused_with_the_real_rule() {
    let (w, server, id) = told("rule", true);
    let refused = say(&w, (STORY, "rule"), &["chat", &id, "working", "x"]);
    assert_eq!(refused.code, 2, "{}", refused.out);
    assert!(
        format!("{}{}", refused.out, refused.err).contains(RULE),
        "{} {}",
        refused.out,
        refused.err
    );
    server.stop();
}

#[test]
fn a_session_with_no_open_ask_is_still_refused() {
    let (w, server, id) = told("noask", false);
    for kind in ["ask", "say"] {
        let run = say(&w, (STORY, "noask"), &["chat", &id, kind, "x"]);
        assert_eq!(run.code, 2, "{kind}: {}", run.out);
        assert!(
            format!("{}{}", run.out, run.err).contains(RULE),
            "{kind}: {} {}",
            run.out,
            run.err
        );
    }
    assert!(
        thread(&server, &id)
            .iter()
            .all(|one| one["fields"]["from"].is_null()),
        "nothing kept"
    );
    server.stop();
}

#[test]
fn a_told_session_that_says_a_kind_that_is_no_tool_is_refused_with_the_real_rule() {
    let (w, server, id) = told("notool", true);
    let refused = say(&w, (STORY, "notool"), &["chat", &id, "plan", "x"]);
    assert_eq!(refused.code, 2, "{}", refused.out);
    assert!(
        format!("{}{}", refused.out, refused.err).contains(RULE),
        "{} {}",
        refused.out,
        refused.err
    );
    server.stop();
}
