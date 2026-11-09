//! The wait for the author, end to end: `prw` run as a program with the fake gh. A pass for a PR where some of your threads
//! wait for an answer waits while the author works (`auto_review.quiet_minutes`); a PR with none, a pass you asked for
//! and 0 minutes wait for nothing. The queue note says until when, and since when a PR waited its turn.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::reviewsworld::{check, CONFIG, T1, T1_5};
use common::World;
use serde_json::{json, Value};

use crate::common::reviewsworld::{card, running, serve, status};

/// GitHub's world: PR 206 of eve, reviewed by you at an older head with one thread of yours, last answered by
/// `last` (you: nobody answered; eve: she did).
fn world(w: &World, last: &str) {
    let thread = json!({"id": "PRRT_1", "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 1,
        "comments": {"nodes": [{"author": {"login": "me", "name": "me"}, "body": "rename it",
            "url": "https://github.com/acme/orders/pull/206#PRRT_1", "createdAt": "2026-11-02T08:00:00Z"}]},
        "last": {"nodes": [{"author": {"login": last}}]}});
    let prs = [(
        206,
        node(
            206,
            "eve",
            "Fix a thing",
            json!({"additions": 8, "deletions": 0, "reviewThreads": {"nodes": [thread]},
                "reviews": {"nodes": [{"id": "r1", "state": "COMMENTED", "body": "Rename it.",
                    "submittedAt": "2026-11-02T08:00:00Z", "author": {"login": "me"}, "commit": {"oid": "old"}}]}}),
        ),
    )];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "206\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
}

fn queued(w: &World, now: &str) -> Value {
    let server = serve(w, now);
    let queued = card(&status(&server), 206)["queued"].clone();
    server.stop();
    queued
}

#[test]
fn a_pass_waits_while_the_author_works_through_your_open_threads_and_then_starts() {
    let w = World::new(CONFIG);
    world(&w, "me");
    check(&w, T1);
    assert!(running(&w).is_empty(), "the author may still be answering");
    let note = queued(&w, T1);
    assert_eq!(note["held"]["reason"], "quiet", "{note}");
    assert_eq!(
        note["quietUntil"], "2026-11-02T10:05:00Z",
        "5 minutes after the push"
    );
    assert_eq!(note["pushes"], false, "{note}");
    // quiet for the 5 minutes: it starts
    check(&w, T1_5);
    assert_eq!(running(&w), ["orders-206-review"]);
}

#[test]
fn a_pass_with_every_thread_answered_or_zero_minutes_or_asked_for_waits_for_nothing() {
    let w = World::new(CONFIG);
    world(&w, "eve");
    check(&w, T1);
    assert_eq!(
        running(&w),
        ["orders-206-review"],
        "eve answered every thread"
    );

    let w = World::new(&CONFIG.replace(
        "\"max_per_day\": 2,",
        "\"max_per_day\": 2, \"quiet_minutes\": 0,",
    ));
    world(&w, "me");
    check(&w, T1);
    assert_eq!(running(&w), ["orders-206-review"], "0 minutes: no wait");

    let w = World::new(CONFIG);
    world(&w, "me");
    check(&w, T1);
    assert!(running(&w).is_empty());
    let asked = common::reviewsworld::prw(&w, T1, &["review-now", "orders", "206"]);
    assert_eq!(asked.code, 0, "{}", asked.err);
    assert_eq!(
        running(&w),
        ["orders-206-review"],
        "Review now does not wait"
    );
}
