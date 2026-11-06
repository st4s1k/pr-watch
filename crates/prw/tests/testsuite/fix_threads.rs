//! A fix session settles its PR's threads itself: `prw threads <repo> <pr>` lists them with their ids and
//! `prw resolve <repo> <thread id>` resolves one, the same reads and writes as a review session's, with no review
//! session. The pr-fix skill and the guard's fix words name both; PR Watch itself never resolves a thread.
use crate::common;

use common::ghworld::answer;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn thread(id: &str, resolved_by: Option<&str>, line: u32, body: &str) -> serde_json::Value {
    json!({"id": id, "isResolved": resolved_by.is_some(), "isOutdated": false, "path": "b.txt", "line": line,
        "resolvedBy": resolved_by.map(|login| json!({"login": login})),
        "comments": {"nodes": [{"author": {"login": "ann"}, "body": body}]}})
}

#[test]
fn a_fix_session_lists_the_threads_and_resolves_the_fixed_one() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let threads = json!({"data": {"repository": {"pullRequest": {"reviewThreads": {"nodes": [
        thread("PRRT_1", None, 1, "why?\nand more"),
        thread("PRRT_2", Some("me"), 2, "rename it"),
    ]}}}}});
    s.world(
        &json!({"answers": [
            answer(&["api", "graphql"], &["reviewThreads(first: 100)"], threads.to_string()),
            answer(&["api", "graphql"], &["resolveReviewThread"], "{}".into()),
        ]})
        .to_string(),
    );

    let list = s.prw_with(
        &[("PR_WATCH_BACKGROUND", "fix-ORD-5-orders-167")],
        "",
        &["threads", "orders", "167"],
    );
    assert_eq!(list.code, 0, "{}", list.err);
    assert_eq!(
        list.out.lines().collect::<Vec<_>>(),
        [
            "PRRT_1 open b.txt:1 why?",
            "PRRT_2 resolved by me b.txt:2 rename it"
        ]
    );

    let done = s.prw_with(
        &[("PR_WATCH_BACKGROUND", "fix-ORD-5-orders-167")],
        "",
        &["resolve", "orders", "PRRT_1"],
    );
    assert_eq!(done.code, 0, "{}", done.err);
    assert_eq!(done.out.trim(), "PRRT_1: resolved");
    let resolves: Vec<String> = s
        .gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("resolveReviewThread"))
        .collect();
    assert_eq!(resolves.len(), 1, "{resolves:?}");
    assert!(resolves[0].contains("id=PRRT_1"), "{resolves:?}");

    let unknown = s.prw(&["threads", "nowhere", "167"]);
    assert_eq!(unknown.code, 1, "{}", unknown.out);
}
