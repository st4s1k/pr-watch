//! A ticket whose session ended with no Stop of yours (dev/specs/ticket-states.md, side state Ended), end to end with
//! the fake Jira and claude: the check starts the session again once (Plan on); after a second end the row says "Its
//! session ended", goes amber with one record in Errors, and offers Resume, which takes the same conversation up again.
use crate::common;

use common::ticketworld::{check_with, post, row, say, serve, setup_with, ticket};
use common::wait;
use serde_json::{json, Value};
use testkit::FakeJira;

const KEY: &str = "API-4849";
const ID: (&str, &str) = ("plan-API-4849-orders", "ended");
const AT: &str = "2026-11-02T09:01:00Z";
const LATER: &str = "2026-11-02T09:06:00Z";

fn resume() -> Value {
    json!({"label": "Resume", "act": "start", "primary": false})
}

/// A ticket started by hand (Plan is on, so the check may start sessions again), planning.
fn planning() -> (common::World, common::server::Server, FakeJira) {
    let (w, jira) = setup_with(
        &[ticket(KEY, "Add the void flag to orders")],
        json!({"auto_plan": true}),
        None,
    );
    let server = serve(&w, ID.1);
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
        true
    );
    w.launches(ID.1, 1);
    assert_eq!(say(&w, ID, &["step", KEY, "plan"]).code, 0);
    (w, server, jira)
}

/// The program of the session quits and its host is gone; no word of it reaches prw.
fn vanishes(w: &common::World) {
    w.s.prw(&["send", ID.0, "quit"]);
    assert!(wait(|| w.sessions().iter().all(|one| one["id"] != ID.0)));
}

fn errors(w: &common::World) -> Vec<Value> {
    w.s.prw(&["errors", "--json"]).json()["errors"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["message"].as_str().unwrap().contains(KEY))
        .cloned()
        .collect()
}

#[test]
fn a_session_that_ended_with_no_stop_is_started_again_once_and_the_second_end_is_yours() {
    let (w, server, _jira) = planning();
    let claude = w.session(ID.0).unwrap()["claude"]
        .as_str()
        .unwrap()
        .to_string();

    // the first end: the check starts it again, with the same conversation, and the row says nothing is wrong
    vanishes(&w);
    check_with(&w, AT, ID.1);
    assert!(wait(|| w.state_of(ID.0) == "working"), "started again");
    let again = w.launches(ID.1, 2).remove(1);
    assert_eq!(
        common::flag(again["args"].as_array().unwrap(), "--resume"),
        claude
    );
    assert_eq!(row(&w, KEY)["now"], Value::Null);
    assert_eq!(row(&w, KEY)["button"], Value::Null);

    // the second end: no third start; the row says it, amber, with Resume; one record, however many checks
    vanishes(&w);
    check_with(&w, LATER, ID.1);
    check_with(&w, "2026-11-02T09:11:00Z", ID.1);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(w.state_of(ID.0), "ended", "not started a third time");
    let drawn = row(&w, KEY);
    assert_eq!(drawn["now"]["text"], "Its session ended");
    assert_eq!(drawn["now"]["tone"], "you");
    assert_eq!(drawn["button"], resume());
    assert_eq!(errors(&w).len(), 1, "{:?}", errors(&w));
    assert_eq!(errors(&w)[0]["count"], 1);

    // Resume takes the same conversation up again; the record clears at the next check
    let pressed = post(&server, "/api/tickets/start", &json!({"key": KEY}));
    assert_eq!(pressed["ok"], true, "{pressed}");
    assert!(wait(|| w.state_of(ID.0) == "working"), "resumed");
    let third = w.launches(ID.1, 3).remove(2);
    assert_eq!(
        common::flag(third["args"].as_array().unwrap(), "--resume"),
        claude
    );
    check_with(&w, "2026-11-02T09:16:00Z", ID.1);
    assert_eq!(row(&w, KEY)["now"], Value::Null);
    assert_eq!(errors(&w).len(), 0, "recovered");
    server.stop();
}

#[test]
fn a_session_whose_end_word_came_twice_is_yours_to_resume_at_once() {
    // the end word started it again (the hook, once); the second left it ended, as API-4849 on 2026-11-05
    let (w, server, _jira) = planning();
    for _ in 0..2 {
        vanishes(&w);
        assert_eq!(w.event(ID.1, ID.0, "end", "").code, 0);
        check_with(&w, AT, ID.1);
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(w.state_of(ID.0), "ended");
    assert_eq!(row(&w, KEY)["now"]["text"], "Its session ended");
    assert_eq!(row(&w, KEY)["button"], resume());
    server.stop();
}
