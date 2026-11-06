//! The first check releases a hold the old Stale-main guard left standing: its change request on a teammate's PR is
//! dismissed once ("released: the Stale-main guard left pr-watch") and what of PR Watch's own no longer holds is folded
//! away. Never a finding, never another reviewer's hold, never a hold on top of your own change request or under a
//! running review. `prw` runs as a program with the fake gh. The old file's tests: tests/test_watcher.py Tidy.
use crate::common;

use common::ghworld::{answer, node, open_prs_with};
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const STALE: &str = "Checks ran against main@c0c0c0c; main is now b0b0b0b. Rebase on main and push so they run again.";
const GONE: &str = "released: the Stale-main guard left pr-watch";

fn review(id: u32, by: &str, state: &str, minute: u32, body: &str) -> Value {
    json!({"id": format!("PRR_{id}"), "databaseId": id, "author": {"login": by}, "state": state,
        "commit": {"oid": "h"}, "url": format!("u/{id}"), "isMinimized": false, "body": body,
        "submittedAt": format!("2026-11-05T10:{minute:02}:00Z")})
}

/// The same review as the REST list gives it.
fn rest(id: u32, by: &str, state: &str, minute: u32, body: &str) -> Value {
    json!({"id": id, "user": {"login": by}, "state": state, "body": body,
        "submitted_at": format!("2026-11-05T10:{minute:02}:00Z")})
}

fn nodes(reviews: &[Value]) -> String {
    json!({"data": {"repository": {"pullRequest": {"reviews": {"nodes": reviews},
        "comments": {"nodes": []}}}}})
    .to_string()
}

fn listed(number: u32, reviews: &[Value]) -> Value {
    let path = format!("repos/acme/orders/pulls/{number}/reviews?per_page=100");
    answer(&["api", &path], &[], json!(reviews).to_string())
}

fn dismissed(id: u32) -> Value {
    let path = format!("repos/acme/orders/pulls/80/reviews/{id}/dismissals");
    answer(&["api", &path], &[], "{}".into())
}

fn sweeping(nodes: String) -> Value {
    answer(
        &["api", "graphql"],
        &["databaseId state isMinimized"],
        nodes,
    )
}

fn folding() -> Value {
    answer(
        &["api", "graphql"],
        &["minimizeComment"],
        json!({"data": {"minimizeComment": {"minimizedComment": {"isMinimized": true}}}})
            .to_string(),
    )
}

/// PR `number` of `by`, with these reviews on it.
fn pr(number: u32, by: &str, reviews: &[Value]) -> (u32, Value) {
    (
        number,
        node(
            number,
            by,
            "ORD-9 A thing",
            json!({"reviews": {"nodes": reviews}}),
        ),
    )
}

fn check(s: &Sandbox) {
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn sandbox(prs: &[(u32, Value)], more: Vec<Value>) -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.unswept();
    open_prs_with(&s, prs, more);
    s
}

fn calls_with(s: &Sandbox, text: &str) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains(text))
        .collect()
}

fn actions(s: &Sandbox) -> String {
    std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
}

#[test]
fn the_first_check_releases_a_standing_hold_folds_it_away_and_does_it_once() {
    let hold = review(8002, "me", "CHANGES_REQUESTED", 1, STALE);
    let s = sandbox(
        &[pr(80, "ann", &[hold])],
        vec![
            listed(80, &[rest(8002, "me", "CHANGES_REQUESTED", 1, STALE)]),
            dismissed(8002),
            sweeping(nodes(&[review(8002, "me", "DISMISSED", 1, STALE)])),
            folding(),
        ],
    );
    check(&s);
    let puts = calls_with(&s, "/dismissals");
    assert_eq!(puts.len(), 1, "{puts:?}");
    assert!(
        puts[0].contains("reviews/8002/dismissals") && puts[0].contains(GONE),
        "{puts:?}"
    );
    assert_eq!(calls_with(&s, "minimizeComment").len(), 1);
    assert!(calls_with(&s, "minimizeComment")[0].contains("id=PRR_8002"));
    let said = actions(&s);
    assert!(
        said.contains(
            "orders PR 80: released from the update (the Stale-main guard left pr-watch): 8002"
        ),
        "{said}"
    );
    assert!(
        said.contains("orders PR 80: folded away 1 released hold"),
        "{said}"
    );
    check(&s);
    assert_eq!(
        calls_with(&s, "/dismissals").len(),
        1,
        "the second check sweeps nothing"
    );
}

#[test]
fn it_dismisses_only_the_guards_own_standing_hold() {
    let hold = |id, by: &str| review(id, by, "CHANGES_REQUESTED", 1, STALE);
    let finding = review(
        8501,
        "me",
        "CHANGES_REQUESTED",
        1,
        "The total is wrong. Please add a test.",
    );
    let on_top = review(8302, "me", "CHANGES_REQUESTED", 2, STALE);
    let own_finding = review(
        8301,
        "me",
        "CHANGES_REQUESTED",
        1,
        "The total is wrong. Please add a test.",
    );
    let lock = review(8402, "me", "CHANGES_REQUESTED", 2, "reviewing: starting.");
    let prs = [
        pr(80, "ann", &[hold(8001, "me")]),
        pr(82, "ann", &[hold(8201, "bob")]),
        pr(83, "ann", &[own_finding, on_top]),
        pr(84, "ann", &[hold(8401, "me"), lock]),
        pr(85, "ann", std::slice::from_ref(&finding)),
    ];
    let rest_of = |reviews: &[(u32, &str, &str, u32, &str)]| {
        reviews
            .iter()
            .map(|r| rest(r.0, r.1, r.2, r.3, r.4))
            .collect::<Vec<_>>()
    };
    let asking = "CHANGES_REQUESTED";
    let finding_words = "The total is wrong. Please add a test.";
    let s = sandbox(
        &prs,
        vec![
            listed(80, &rest_of(&[(8001, "me", asking, 1, STALE)])),
            listed(
                83,
                &rest_of(&[
                    (8301, "me", asking, 1, finding_words),
                    (8302, "me", asking, 2, STALE),
                ]),
            ),
            listed(
                84,
                &rest_of(&[
                    (8401, "me", asking, 1, STALE),
                    (8402, "me", asking, 2, "reviewing: starting."),
                ]),
            ),
            listed(85, &rest_of(&[(8501, "me", asking, 1, finding_words)])),
            dismissed(8001),
            sweeping(nodes(&[])),
        ],
    );
    check(&s);
    let puts = calls_with(&s, "/dismissals");
    assert_eq!(
        puts.len(),
        1,
        "only the standing hold of the guard: {puts:?}"
    );
    assert!(
        puts[0].contains("pulls/80/reviews/8001/dismissals"),
        "{puts:?}"
    );
}
