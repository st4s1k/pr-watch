//! Your answer to a ticket's question that did not reach its session stays in the card's box, and the question stays
//! open; the next Send tells the session. The send is an irreversible act: its own test.
use crate::common;

use common::ticketworld::{post, row, say, serve, setup, stage, ticket};
use serde_json::{json, Value};

const ID: (&str, &str) = ("plan-API-6002", "unsent");

fn question(w: &common::World) -> Value {
    row(w, "API-6002")["card"]["questions"][0].clone()
}

fn answer(server: &common::server::Server, w: &common::World, text: &str) -> Value {
    post(
        server,
        "/api/tickets/answer",
        &json!({"key": "API-6002", "text": text, "version": stage(w, "API-6002")["version"]}),
    )
}

#[test]
fn an_answer_the_session_did_not_get_stays_in_the_box_and_the_question_stays_open() {
    let (w, _jira) = setup(&[ticket("API-6002", "Add the void flag")]);
    let server = serve(&w, "unsent");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-6002"}));
    assert_eq!(started["ok"], true, "{started}");
    w.launches("unsent", 1);
    assert_eq!(say(&w, ID, &["ask", "API-6002", "Which flag?"]).code, 0);
    assert_eq!(question(&w)["unsent"], Value::Null);

    // its window is gone: the answer cannot be told
    let pid = w.session(ID.0).unwrap()["pid"].as_u64().unwrap();
    let killed = std::process::Command::new("kill")
        .args(["-9", &pid.to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    let refused = answer(&server, &w, "the nullable one");
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("did not get your answer"),
        "{refused}"
    );
    let shown = question(&w);
    assert_eq!(
        shown["text"], "Which flag?",
        "the question stays open: {shown}"
    );
    assert_eq!(shown["unsent"], "the nullable one", "{shown}");
    server.stop();
}
