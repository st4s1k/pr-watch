use serde_json::{json, Value};

use super::*;

struct Shape {
    word: TicketWord,
    said: &'static [&'static str],
    request: Value,
}

fn shape(word: TicketWord, said: &'static [&'static str], request: Value) -> Shape {
    Shape {
        word,
        said,
        request,
    }
}

#[test]
fn a_ticket_word_is_the_same_button_as_the_press() {
    let shapes = [
        shape(TicketWord::Start, &["PRJ-1"], json!({"key": "PRJ-1"})),
        shape(
            TicketWord::Start,
            &["PRJ-1", "on"],
            json!({"key": "PRJ-1", "full": true}),
        ),
        shape(
            TicketWord::Start,
            &["PRJ-1", "off"],
            json!({"key": "PRJ-1", "full": false}),
        ),
        shape(TicketWord::Build, &["PRJ-1"], json!({"key": "PRJ-1"})),
        shape(TicketWord::Mine, &["PRJ-1"], json!({"key": "PRJ-1"})),
        shape(
            TicketWord::Auto,
            &["PRJ-1", "on"],
            json!({"key": "PRJ-1", "on": true}),
        ),
        shape(
            TicketWord::Auto,
            &["PRJ-1", "off"],
            json!({"key": "PRJ-1", "on": false}),
        ),
        shape(
            TicketWord::JiraMove,
            &["PRJ-1", "merged", "yes"],
            json!({"key": "PRJ-1", "point": "merged", "yes": true}),
        ),
        shape(
            TicketWord::JiraMove,
            &["PRJ-1", "merged", "no"],
            json!({"key": "PRJ-1", "point": "merged", "yes": false}),
        ),
        shape(
            TicketWord::Answer,
            &["PRJ-1", "Use the flag"],
            json!({"key": "PRJ-1", "text": "Use the flag"}),
        ),
        shape(
            TicketWord::Mark,
            &["PRJ-1", "0", "accept"],
            json!({"key": "PRJ-1", "marks": [{"n": 0, "accept": true}]}),
        ),
        shape(
            TicketWord::Mark,
            &["PRJ-1", "1", "clear"],
            json!({"key": "PRJ-1", "marks": [{"n": 1, "clear": true}]}),
        ),
        shape(
            TicketWord::Mark,
            &["PRJ-1", "2", "answer", "No"],
            json!({"key": "PRJ-1", "marks": [{"n": 2, "text": "No"}]}),
        ),
        shape(
            TicketWord::Choose,
            &["PRJ-1", "d1", "0", "1"],
            json!({"key": "PRJ-1", "id": "d1", "question": 0, "choice": 1}),
        ),
        shape(
            TicketWord::Question,
            &["PRJ-1", "q1", "Default false"],
            json!({"key": "PRJ-1", "id": "q1", "text": "Default false", "link": ""}),
        ),
        shape(
            TicketWord::Question,
            &["PRJ-1", "q1", "Default false", "https://example.test/d"],
            json!({"key": "PRJ-1", "id": "q1", "text": "Default false", "link": "https://example.test/d"}),
        ),
        shape(
            TicketWord::QuestionDismiss,
            &["PRJ-1", "q1"],
            json!({"key": "PRJ-1", "id": "q1"}),
        ),
    ];
    for Shape {
        word,
        said,
        request,
    } in &shapes
    {
        assert_eq!(
            TicketButton::said(*word, said),
            Ok(TicketButton::parse(*word, request)),
            "{word:?} {said:?}"
        );
        assert_eq!(TicketButton::parse(*word, request).key(), "PRJ-1");
    }
}

#[test]
fn a_ticket_word_with_no_press_says_why() {
    let line = |word, said: &[&str]| {
        TicketButton::said(word, said)
            .expect_err("no such press")
            .line
    };

    let stop = line(TicketWord::Stop, &["PRJ-1"]);
    assert!(stop.contains("session-no-end"), "{stop}");
    let unclaim = line(TicketWord::Unclaim, &["PRJ-1"]);
    assert!(
        unclaim.contains("ticket-workflow unclaim-ticket <KEY>"),
        "{unclaim}"
    );
    let auto = line(TicketWord::Auto, &["PRJ-1", "maybe"]);
    assert!(
        auto.contains("usage: ticket-workflow press auto <KEY> on|off"),
        "{auto}"
    );
}
