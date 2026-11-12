//! A ticket session's round of questions, end to end: `prw ask` takes several questions, each with a recommended answer
//! and a why; My tickets shows them one by one; the presses of Accept, Write your own and Accept all are kept on the
//! ticket; the last answer sends the whole round to the session as one message. A refused send keeps the last answer
//! unkept, so the next press sends again. The send is an irreversible act: its own test.
use crate::common;

use common::ticketworld::{post, row, say, serve, setup, ticket};
use serde_json::{json, Value};

const ID: (&str, &str) = ("API-6001-orders-plan", "round");

fn round(w: &common::World, extra: &[&str]) -> Vec<String> {
    let mut words = vec![
        "ask",
        "API-6001",
        "Which flag?",
        "--recommended",
        "A nullable one",
        "--why",
        "Orders may have none",
        "Where is it stored?",
    ];
    words.extend_from_slice(extra);
    let asked = say(w, ID, &words);
    assert_eq!(asked.code, 0, "{}", asked.err);
    words.iter().map(|word| word.to_string()).collect()
}

fn card(w: &common::World) -> Value {
    row(w, "API-6001")["card"]["questions"][0].clone()
}

fn mark(server: &common::server::Server, marks: Value) -> Value {
    post(
        server,
        "/api/tickets/mark",
        &json!({"key": "API-6001", "marks": marks}),
    )
}

#[test]
fn a_round_shows_as_questions_and_goes_to_the_session_as_one_message() {
    let (w, _jira) = setup(&[ticket("API-6001", "Add the void flag")]);
    let server = serve(&w, "round");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-6001"}));
    assert_eq!(started["ok"], true, "{started}");
    w.launches("round", 1);
    round(&w, &[]);

    let shown = card(&w);
    assert_eq!(
        shown["text"], "1. Which flag? 2. Where is it stored?",
        "{shown}"
    );
    assert_eq!(shown["answer"], json!(null));
    assert_eq!(shown["left"], 2);
    assert_eq!(shown["acceptAll"], true);
    assert_eq!(shown["round"][0]["recommended"], "A nullable one");
    assert_eq!(shown["round"][0]["why"], "Orders may have none");
    assert_eq!(shown["round"][0]["text"], "Which flag?");
    assert_eq!(shown["round"][1]["recommended"], "");
    assert_eq!(shown["round"][1]["said"], "");

    // refused: no such question, nothing to accept on the second, empty words; nothing is kept
    for bad in [
        json!([{"n": 5, "accept": true}]),
        json!([{"n": 1, "accept": true}]),
        json!([{"n": 1, "text": "  "}]),
    ] {
        let refused = mark(&server, bad.clone());
        assert_eq!(refused["ok"], false, "{bad}: {refused}");
    }
    assert_eq!(card(&w)["left"], 2);

    // accept one: kept, so a reload shows it; the session hears nothing yet
    let one = mark(&server, json!([{"n": 0, "accept": true}]));
    assert_eq!(one["ok"], true, "{one}");
    let shown = card(&w);
    assert_eq!(
        shown["round"][0]["said"], "Accepted: A nullable one",
        "{shown}"
    );
    assert_eq!(shown["left"], 1);
    assert_eq!(
        shown["acceptAll"], false,
        "the open one has no recommended answer"
    );
    let typed = || std::fs::read_to_string(w.log("round")).unwrap_or_default();
    assert!(!typed().contains("round of questions"), "told too early");

    // a mark can be cleared and set again
    let cleared = mark(&server, json!([{"n": 0, "clear": true}]));
    assert_eq!(cleared["ok"], true, "{cleared}");
    assert_eq!(card(&w)["round"][0]["said"], "");
    mark(&server, json!([{"n": 0, "accept": true}]));

    // write the other: the round goes as one message
    let last = mark(&server, json!([{"n": 1, "text": "In the orders table"}]));
    assert_eq!(last["ok"], true, "{last}");
    assert!(common::wait(|| typed().contains("round of questions")));
    let told = typed();
    assert_eq!(told.matches("round of questions").count(), 1, "{told}");
    assert!(told.contains("1. Which flag?"), "{told}");
    assert!(
        told.contains("Accepted your recommended answer: A nullable one"),
        "{told}"
    );
    assert!(told.contains("2. Where is it stored?"), "{told}");
    assert!(told.contains("Their answer: In the orders table"), "{told}");
    assert_eq!(
        card(&w),
        json!(null),
        "the question is answered: the card asks nothing"
    );
    server.stop();
}

#[test]
fn accept_all_keeps_a_written_answer_and_unask_clears_the_round() {
    let (w, _jira) = setup(&[ticket("API-6001", "Add the void flag")]);
    let server = serve(&w, "round");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-6001"}));
    assert_eq!(started["ok"], true, "{started}");
    w.launches("round", 1);
    let said = say(
        &w,
        ID,
        &[
            "ask",
            "API-6001",
            "One?",
            "--recommended",
            "r1",
            "Two?",
            "--recommended",
            "r2",
        ],
    );
    assert_eq!(said.code, 0, "{}", said.err);
    mark(&server, json!([{"n": 0, "text": "mine"}]));
    let all = mark(
        &server,
        json!([{"n": 0, "accept": true}, {"n": 1, "accept": true}]),
    );
    assert_eq!(all["ok"], true, "{all}");
    let typed = || std::fs::read_to_string(w.log("round")).unwrap_or_default();
    assert!(common::wait(|| typed().contains("round of questions")));
    let told = typed();
    assert!(
        told.contains("Their answer: mine"),
        "a written answer stays: {told}"
    );
    assert!(
        told.contains("Accepted your recommended answer: r2"),
        "{told}"
    );

    // taken back: the round is gone and a press finds nothing
    round(&w, &[]);
    let gone = say(&w, ID, &["unask", "API-6001", "answered", "elsewhere"]);
    assert_eq!(gone.code, 0, "{}", gone.err);
    assert_eq!(card(&w), json!(null));
    let late = mark(&server, json!([{"n": 0, "accept": true}]));
    assert_eq!(late["ok"], false, "{late}");

    // one plain question has no round
    assert_eq!(say(&w, ID, &["ask", "API-6001", "Plain?"]).code, 0);
    let plain = card(&w);
    assert_eq!(plain["text"], "Plain?");
    assert_eq!(plain["round"], json!(null), "{plain}");
    server.stop();
}

#[test]
fn a_flag_with_no_question_or_no_value_is_refused_with_the_usage_line() {
    let (w, _jira) = setup(&[ticket("API-6001", "Add the void flag")]);
    for words in [
        vec!["ask", "API-6001", "--recommended", "An answer"],
        vec!["ask", "API-6001", "A question?", "--why"],
        vec!["ask", "API-6001", "A question?", "--recommended"],
    ] {
        let refused = say(&w, ID, &words);
        assert_eq!(refused.code, 2, "{words:?}: {}", refused.out);
        assert!(
            refused.err.contains("usage: prw ask"),
            "{words:?}: {}",
            refused.err
        );
    }
}

#[test]
fn a_refused_send_keeps_the_last_answer_unkept_so_the_next_press_sends_again() {
    // no session runs on the ticket: the round cannot be told
    let (w, _jira) = setup(&[ticket("API-6001", "Add the void flag")]);
    let server = serve(&w, "round");
    round(&w, &[]);
    let first = mark(&server, json!([{"n": 0, "accept": true}]));
    assert_eq!(first["ok"], true, "the first answer is kept: {first}");

    let refused = mark(&server, json!([{"n": 1, "text": "In the orders table"}]));
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(
        refused["message"].as_str().unwrap().contains("no session"),
        "{refused}"
    );
    let again = mark(&server, json!([{"n": 1, "text": "In the orders table"}]));
    assert_eq!(
        again["ok"], false,
        "the last answer was not kept: it sends again: {again}"
    );
    let typed = std::fs::read_to_string(w.log("round")).unwrap_or_default();
    assert!(!typed.contains("round of questions"), "{typed}");
    server.stop();
}

#[test]
fn my_tickets_loads_the_part_that_draws_a_round() {
    let (w, _jira) = setup(&[ticket("API-6001", "Add the void flag")]);
    let server = serve(&w, "roundpart");
    let later = server
        .api("GET", "/api/later?name=mytickets", &json!({}))
        .json();
    for (kind, name) in [("js", "answerround.js"), ("css", "answerround.css")] {
        assert!(
            later[kind]
                .as_str()
                .unwrap()
                .contains(&format!("/* ui/answerround/{name} */")),
            "{name} is not among My tickets' parts"
        );
    }
    server.stop();
}
