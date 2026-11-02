//! A ticket's questions for others and its decisions, end to end over the server: a question its session left with
//! `prw question` is listed on the tab, your answer (a text and the link to where it was decided) goes to the session,
//! is kept with the question and becomes a decision of the story; an agreement you add yourself is a decision too.
//! An answer with no link, or none, or a question that is not there, is refused and tells nothing.
use crate::common;

use common::ticketworld::{post, say, serve, setup, ticket};
use serde_json::json;

const LINK: &str = "https://chat.example.test/thread/42";

#[test]
fn an_answer_to_a_question_for_others_goes_to_the_session_and_becomes_a_decision() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve(&w, "others");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    let id = ("plan-API-5121-orders", "others");
    let parts = w.s.home().join("q.json");
    std::fs::write(
        &parts,
        r#"{"title": "Nullable flag", "parts": ["Is the flag nullable?"]}"#,
    )
    .unwrap();
    let file = parts.to_str().unwrap();
    let asked = say(
        &w,
        id,
        &[
            "question", "API-5121", "--for", "ann", "--blocks", "none", "--file", file,
        ],
    );
    assert_eq!(asked.code, 0, "{}", asked.err);

    // the tab lists it, newest first
    let tab = server
        .get(&format!("/api/tickets?t={}", server.token))
        .json();
    assert_eq!(tab["questions"][0]["id"], "q1", "{tab}");
    assert_eq!(tab["questions"][0]["key"], "API-5121");
    assert_eq!(tab["questions"][0]["for"], "ann");
    assert_eq!(tab["questions"][0]["answer"], json!(null));

    // refused: no link, no text, no such question, and nothing is told
    for body in [
        json!({"key": "API-5121", "id": "q1", "text": "No, it is not", "link": ""}),
        json!({"key": "API-5121", "id": "q1", "text": "  ", "link": LINK}),
        json!({"key": "API-5121", "id": "q9", "text": "No", "link": LINK}),
    ] {
        let refused = post(&server, "/api/tickets/question", &body);
        assert_eq!(refused["ok"], false, "{body}: {refused}");
    }
    let typed = || std::fs::read_to_string(w.log("others")).unwrap_or_default();
    assert!(!typed().contains("answered question"), "nothing was told");

    // the answer: the session hears it with its link, the question keeps it, the story has the decision
    let sent_ok = post(
        &server,
        "/api/tickets/question",
        &json!({"key": "API-5121", "id": "q1", "text": "No, it is not nullable", "link": LINK}),
    );
    assert_eq!(sent_ok["ok"], true, "{sent_ok}");
    assert!(common::wait(|| typed().contains("prw decided API-5121 q1")));
    let told = typed();
    assert!(
        told.contains("No, it is not nullable") && told.contains(LINK),
        "{told}"
    );
    assert!(told.contains("prw decided API-5121 q1"), "{told}");
    let tab = sent_ok["answer"].clone();
    assert_eq!(
        tab["questions"][0]["answer"]["text"],
        "No, it is not nullable"
    );
    assert_eq!(tab["decisions"]["API-5121"][0]["link"], LINK);
    assert_eq!(tab["decisions"]["API-5121"][0]["question"], "API-5121/q1");

    // an agreement of your own: text and link, newest first
    let added = post(
        &server,
        "/api/tickets/decision",
        &json!({"key": "API-5121", "text": "Ship it behind the flag", "link": LINK}),
    );
    assert_eq!(added["ok"], true, "{added}");
    assert_eq!(
        added["answer"]["decisions"]["API-5121"][0]["text"],
        "Ship it behind the flag"
    );
    assert_eq!(
        added["answer"]["decisions"]["API-5121"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let bad = post(
        &server,
        "/api/tickets/decision",
        &json!({"key": "API-5121", "text": "x", "link": "no"}),
    );
    assert_eq!(bad["ok"], false);
    server.stop();
}
