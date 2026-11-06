//! The act of creating a Jira ticket, on its own: `prw` run as a program with the fake Jira logging every request.
//! The draft's edits, the preview and the chat's words send nothing; your press of Create sends one create, with the
//! body converted for Jira; a ticket that looks the same sends nothing until you answer "Create anyway?".
use crate::common;

use common::chatworld::{get, jira_with_create, open, serve_at, story};
use common::ticketworld::{post, say, world_of, T0};
use serde_json::{json, Value};

#[test]
fn a_ticket_is_created_once_on_your_press_and_a_likely_duplicate_waits_for_your_answer() {
    let jira = jira_with_create(&[story("API-5121", "Add the void flag to orders")]);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    common::ticketworld::check(&w, T0);
    let before = jira.writes().len();
    let server = serve_at(&w, "act", T0);
    let id = open(&server, "New ticket", json!({"about": "retry"}));
    let session = format!("chat-{id}");
    let run = |words: &[&str]| say(&w, (&session, "act"), words);

    // the edits, the card and the preview send nothing
    for words in [
        vec![
            "ticket-draft",
            &id,
            "set",
            "type=Task",
            "project=api",
            "summary=Add the retry flag",
        ],
        vec![
            "ticket-draft",
            &id,
            "set",
            "customfield_10300=1 (Orders)",
            "looks-like=API-5121",
        ],
        vec![
            "ticket-draft",
            &id,
            "body",
            "# Add the retry flag\n\nStop after three tries.\n",
        ],
        vec!["ticket-draft", &id, "show"],
        vec!["chat", &id, "say", "Here is the draft."],
    ] {
        let said = run(&words);
        assert_eq!(said.code, 0, "{words:?}: {}", said.err);
    }
    let draft = get(&server, &format!("/api/newticket/draft?chat={id}"));
    assert_eq!(draft["looksLike"], "API-5121", "{draft}");
    assert_eq!(jira.writes().len(), before, "{:?}", jira.writes());

    // a ticket that looks the same: nothing is sent until you answer
    let version = draft["version"].clone();
    let held = post(
        &server,
        "/api/newticket/create",
        &json!({"chat": id, "version": version}),
    );
    assert_eq!(held["ok"], false, "{held}");
    assert!(
        held["message"].as_str().unwrap().contains("Create anyway?"),
        "{held}"
    );
    assert_eq!(held["duplicate"], "API-5121");
    assert_eq!(
        jira.writes().len(),
        before,
        "a likely duplicate sends nothing"
    );

    // your answer sends one create with the converted body, and a second press sends nothing more
    let made = post(
        &server,
        "/api/newticket/create",
        &json!({"chat": id, "version": version, "anyway": true}),
    );
    assert_eq!(made["ok"], true, "{made}");
    let writes = jira.writes();
    assert_eq!(writes.len(), before + 1, "{writes:?}");
    let sent: Value = serde_json::from_str(&writes[before].body).unwrap();
    assert_eq!(sent["fields"]["description"]["type"], "doc");
    assert!(sent["fields"]["description"]
        .to_string()
        .contains("Stop after three tries."));
    assert_eq!(sent["fields"]["customfield_10300"]["id"], "1");
    let again = post(
        &server,
        "/api/newticket/create",
        &json!({"chat": id, "anyway": true}),
    );
    assert_eq!(again["ok"], false);
    assert_eq!(jira.writes().len(), before + 1);
    server.stop();
}
