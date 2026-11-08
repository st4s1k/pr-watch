//! A PR of yours in Fixing: with its Auto-fix off you own it, so it is never parked at 70 minutes; with Auto-fix on the
//! fix session owns it and the park comes. `prw` runs as a program in the sandbox with the fake gh.
use crate::common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const T0: &str = "2026-11-08T09:00:00Z";
const T71: &str = "2026-11-08T10:11:00Z";

fn sandbox() -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "check_interval": 120, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    );
    s
}

fn picture(s: &Sandbox, at: &str) {
    let picture = json!({
        "key": "orders#182", "mine": true, "head": "h1", "base": "main", "main": "main", "findings": 1,
        "reviews": [{"by": "me", "state": "COMMENTED", "head": "h1", "mine": true}],
    });
    let body = json!({"pictures": [picture]}).to_string();
    let run = s.prw_with(&[("PRW_NOW", at)], &body, &["state", "pictures", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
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

#[test]
fn fixing_with_auto_fix_off_never_parks() {
    let s = sandbox();
    picture(&s, T0);
    picture(&s, T71);
    assert_eq!(parked(&s), json!({"state": "fixing", "parked": false}));
}

#[test]
fn fixing_with_auto_fix_on_parks_after_70_minutes() {
    let s = sandbox();
    picture(&s, T0);
    let on = s.prw(&["switch", "orders#182", "auto_fix", "on"]);
    assert_eq!(on.code, 0, "{}", on.err);
    picture(&s, T71);
    assert_eq!(parked(&s), json!({"state": "fixing", "parked": true}));
}
