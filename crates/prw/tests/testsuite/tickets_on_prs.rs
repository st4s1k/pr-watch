//! A ticket row whose session runs links to its card on My PRs (`onPrs`); a row nothing runs on has no link.
use crate::common;

use common::ticketworld::{post, row, serve, setup, ticket};
use serde_json::{json, Value};

#[test]
fn a_row_whose_session_runs_links_to_its_card_on_my_prs() {
    let (w, _jira) = setup(&[
        ticket("API-6003", "Add the void flag"),
        ticket("API-6004", "Fix the rounding"),
    ]);
    let server = serve(&w, "onprs");
    assert_eq!(row(&w, "API-6003")["onPrs"], Value::Null);

    let started = post(&server, "/api/tickets/start", &json!({"key": "API-6003"}));
    assert_eq!(started["ok"], true, "{started}");
    let running = row(&w, "API-6003");
    assert_eq!(running["onPrs"], "#my-prs/ticket/API-6003", "{running}");
    assert_eq!(running["button"], Value::Null, "{running}");
    assert_eq!(
        row(&w, "API-6004")["onPrs"],
        Value::Null,
        "nothing runs on the other"
    );
    server.stop();
}
