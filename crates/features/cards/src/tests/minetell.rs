use serde_json::{json, Value};

use super::MineTell;

/// An entry of `myPrs` whose session is told, with `tell` as `prw` keeps it.
fn pr(tell: Value, findings: Value, told: Value) -> Value {
    json!({
        "repo": "api", "number": 221,
        "review": {"findings": findings},
        "thread": {"tell": tell, "told": told},
    })
}

fn moves(pr: &Value) -> Vec<String> {
    let said = MineTell::of(pr).json();
    said["moves"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|one| one["do"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn a_session_that_is_told_can_be_stopped() {
    let tell = json!({"state": "telling", "name": "API-12-api-fix", "session": "s12"});
    assert_eq!(moves(&pr(tell, json!([]), json!({}))), ["stop"]);
}

#[test]
fn a_session_stopped_can_be_told_again() {
    let tell = json!({"state": "stopped", "name": "API-12-api-fix", "session": "s12"});
    assert_eq!(moves(&pr(tell, json!([]), json!({}))), ["again"]);
}

#[test]
fn a_message_that_did_not_reach_the_session_is_told_again_not_stopped() {
    let tell = json!({"state": "telling", "name": "API-12-api-fix", "session": "s12",
        "told": {"status": "not delivered"}});
    assert_eq!(moves(&pr(tell, json!([]), json!({}))), ["again"]);
}

#[test]
fn a_session_that_ended_can_be_started_anew() {
    let tell = json!({"state": "ended", "name": null, "session": null});
    assert_eq!(moves(&pr(tell, json!([]), json!({}))), ["start"]);
}

#[test]
fn leftovers_of_an_earlier_session_are_kept_or_set_aside_and_no_session_starts() {
    let tell = json!({"state": "ended", "leftovers": ["src/upload.rs"]});
    assert_eq!(moves(&pr(tell, json!([]), json!({}))), ["keep", "throw"]);
}

#[test]
fn a_card_with_no_move_says_nothing_of_its_session() {
    let tell = json!({"state": "none"});
    assert!(MineTell::of(&pr(tell, json!([]), json!({})))
        .json()
        .is_null());
}

#[test]
fn send_all_waits_for_a_finding_that_is_open_and_not_told() {
    let findings = json!([{"id": "f1", "mark": ""}, {"id": "f2", "mark": "done"}]);
    let tell = json!({"state": "telling"});
    assert!(MineTell::of(&pr(tell.clone(), findings.clone(), json!({}))).send_all());
    assert!(!MineTell::of(&pr(tell.clone(), findings, json!({"f1": {"at": "x"}}))).send_all());
    let marked = json!([{"id": "f2", "mark": "done"}]);
    assert!(!MineTell::of(&pr(tell, marked, json!({}))).send_all());
}
