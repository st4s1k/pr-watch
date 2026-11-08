//! A PR In review while its review pass is queued, running or paused is not parked at 10 minutes: it waits on the pass,
//! which has its own limits. With the pass ended, no pass, or a private review off, the park comes. `prw` runs as a
//! program in the sandbox with the fake gh.
use crate::common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const T0: &str = "2026-11-08T09:00:00Z";
const T1: &str = "2026-11-08T09:01:00Z";
const T12: &str = "2026-11-08T09:12:00Z";

fn sandbox() -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "check_interval": 120, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    );
    s
}

fn picture(s: &Sandbox, at: &str, mine: bool, head: &str) {
    let picture = json!({
        "key": "orders#182", "mine": mine, "head": head, "base": "main", "main": "main", "reviews": [],
    });
    let body = json!({"pictures": [picture]}).to_string();
    let run = s.prw_with(&[("PRW_NOW", at)], &body, &["state", "pictures", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn pass(s: &Sandbox, moves: &[&str]) {
    for word in moves {
        let run = s.prw_with(
            &[("PRW_NOW", T0)],
            "",
            &["state", "move", "pass", "orders#182", word, "--by", "app"],
        );
        assert_eq!(run.code, 0, "{word}: {}", run.err);
    }
}

fn parked(s: &Sandbox) -> Value {
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    let (state, parked): (String, i64) = db
        .query_row(
            "SELECT state, parked FROM states WHERE tbl = 'pr' AND key = 'orders#182'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    json!({"state": state, "parked": parked == 1})
}

/// A PR first seen at T0 (it waits), a new head and the pass moved by `moves` at T1 (In review from then, if the pass is
/// coming), the pictures again 11 minutes later.
fn after_11_minutes(moves: &[&str], mine: bool) -> Value {
    let s = sandbox();
    picture(&s, T0, mine, "h1");
    pass(&s, moves);
    picture(&s, T1, mine, "h2");
    assert_eq!(parked(&s), json!({"state": "in_review", "parked": false}));
    picture(&s, T12, mine, "h2");
    parked(&s)
}

#[test]
fn in_review_with_its_pass_queued_is_not_parked() {
    assert_eq!(
        after_11_minutes(&["queue"], false),
        json!({"state": "in_review", "parked": false})
    );
}

#[test]
fn in_review_with_its_pass_running_is_not_parked() {
    assert_eq!(
        after_11_minutes(&["queue", "start"], false),
        json!({"state": "in_review", "parked": false})
    );
}

#[test]
fn in_review_with_its_pass_paused_is_not_parked() {
    assert_eq!(
        after_11_minutes(&["queue", "start", "pause"], false),
        json!({"state": "in_review", "parked": false})
    );
}

#[test]
fn yours_in_review_with_its_pass_queued_is_not_parked() {
    assert_eq!(
        after_11_minutes(&["queue"], true),
        json!({"state": "in_review", "parked": false})
    );
}

#[test]
fn yours_in_review_with_its_pass_ended_parks() {
    assert_eq!(
        after_11_minutes(&["queue", "drop"], true),
        json!({"state": "in_review", "parked": true})
    );
}

#[test]
fn yours_in_review_with_no_pass_parks() {
    assert_eq!(
        after_11_minutes(&[], true),
        json!({"state": "in_review", "parked": true})
    );
}
