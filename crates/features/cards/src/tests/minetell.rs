use serde_json::{json, Value};

use super::MineTell;

fn pr(tell: &Value, findings: &Value, told: &Value) -> Value {
    json!({
        "repo": "api", "number": 221,
        "review": {"findings": findings},
        "thread": {"tell": tell, "told": told},
    })
}

fn moves(pr: &Value) -> Vec<String> {
    MineTell::of(pr).typed().map_or_else(Vec::new, |tell| {
        tell.moves.into_iter().map(|one| one.word).collect()
    })
}

#[test]
fn a_session_that_is_told_can_be_stopped() {
    let tell = json!({"state": "telling", "name": "API-12-api-fix", "session": "s12"});
    assert_eq!(moves(&pr(&tell, &json!([]), &json!({}))), ["stop"]);
}

#[test]
fn a_session_stopped_can_be_told_again() {
    let tell = json!({"state": "stopped", "name": "API-12-api-fix", "session": "s12"});
    assert_eq!(moves(&pr(&tell, &json!([]), &json!({}))), ["again"]);
}

#[test]
fn leftovers_of_an_earlier_session_are_kept_or_set_aside() {
    let tell = json!({"state": "none", "leftovers": ["src/upload.rs"]});
    assert_eq!(moves(&pr(&tell, &json!([]), &json!({}))), ["keep", "throw"]);
}

#[test]
fn a_card_with_no_move_says_nothing_of_its_session() {
    let tell = json!({"state": "none"});
    assert!(MineTell::of(&pr(&tell, &json!([]), &json!({})))
        .typed()
        .is_none());
}

#[test]
fn send_all_waits_for_a_finding_that_is_open_and_not_told() {
    let findings = json!([{"id": "f1", "mark": ""}, {"id": "f2", "mark": "done"}]);
    let tell = json!({"state": "telling"});
    assert!(MineTell::of(&pr(&tell, &findings, &json!({}))).send_all());
    assert!(!MineTell::of(&pr(&tell, &findings, &json!({"f1": {"at": "x"}}))).send_all());
    let marked = json!([{"id": "f2", "mark": "done"}]);
    assert!(!MineTell::of(&pr(&tell, &marked, &json!({}))).send_all());
}
