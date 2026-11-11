//! An answer of your session to a finding wakes the private review (orders#180 f3, 2026-11-06: Debating for 39 minutes
//! with no review to answer it). End to end: `prw` runs as a program with real git on a temp remote, the fake gh and
//! the fake claude; the clock is `PRW_NOW`.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::gitworld::{kept, remote, BRANCH, TITLE};
use common::{tag_env, wait, World};
use serde_json::{json, Value};
use testkit::Run;

const T0: &str = "2026-11-02T10:00:00Z";
const T1: &str = "2026-11-02T10:01:00Z";
const T2: &str = "2026-11-02T10:02:00Z";
const T3: &str = "2026-11-02T10:03:00Z";
const T4: &str = "2026-11-02T10:04:00Z";
const T5: &str = "2026-11-02T10:05:00Z";
const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "mine": {"on": true}, "quiet_minutes": 0, "at_once": {"prs": 1, "mine": 1}}}"#;
const REVIEW: &str = "ORD-5-orders-167-review";
const F1: &str = "orders-167-f1";
const ANSWER: &str = "No change needed: the head already has this";

fn github(w: &World, head: &str) {
    let fields = json!({"headRefOid": head, "headRefName": BRANCH});
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", TITLE, fields))]).to_string()),
        ]})
        .to_string(),
    );
}

fn prw(w: &World, now: &str, words: &[&str]) -> Run {
    *w.now.borrow_mut() = now.into();
    let (args, log) = (w.log("debate-args"), w.log("debate"));
    let mut env = tag_env(&args, &log).to_vec();
    env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
    w.run(&env, "", words)
}

fn ok(run: Run) -> String {
    assert_eq!(run.code, 0, "{}", run.err);
    run.out
}

fn session(w: &World, words: &[&str]) -> Run {
    w.run(&[("PR_WATCH_BACKGROUND", REVIEW)], "", words)
}

fn state(w: &World) -> String {
    kept(&w.s, "orders#167")["state"].as_str().unwrap().into()
}

fn item(w: &World, id: &str) -> String {
    let list = w.s.prw(&["state", "items", "orders#167", "--json"]).json();
    list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["item"] == id)
        .map_or(String::new(), |row| row["state"].as_str().unwrap().into())
}

fn session_ends(w: &World) {
    w.s.prw(&["send", REVIEW, "quit"]);
    assert!(wait(|| w.sessions().is_empty()), "the host ended");
}

/// The review of the head found one critical finding f1; the pass is over and the PR is in Fixing.
fn found_one() -> (World, String) {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote.head);
    ok(prw(&w, T0, &["check", "--once"]));
    ok(prw(&w, T1, &["check", "--once"]));
    assert_eq!(
        w.state_of(REVIEW),
        "working",
        "the second look starts the review"
    );
    let start = session(&w, &["review", "self-start", "orders", "167"]);
    let file = file_of(&start.out);
    let found = json!([{"file": "b.txt", "line": 1, "title": "The cap is 1200 months", "problem": "Other tests' orders are hit.",
        "fix": "", "severity": "critical"}]);
    let text = json!({"head": remote.head, "summary": "one", "findings": found, "fixed": []});
    std::fs::write(&file, text.to_string()).unwrap();
    ok(session(
        &w,
        &["review", "self-end", "orders", "167", "--file", &file],
    ));
    session_ends(&w);
    assert_eq!(state(&w), "fixing");
    common::auto_on(&w.s, "orders#167");
    (w, remote.head)
}

fn file_of(out: &str) -> String {
    out.lines()
        .find_map(|line| line.strip_prefix("findings file: "))
        .unwrap_or_else(|| panic!("no findings file: {out}"))
        .to_string()
}

#[test]
fn the_answer_of_your_session_wakes_the_review_and_the_fix_session_is_not_told_the_finding_again() {
    let (w, head) = found_one();
    ok(prw(
        &w,
        T1,
        &["settled", "orders", "167", F1, "no-change", ANSWER],
    ));
    assert_eq!(item(&w, F1), "debating");
    ok(prw(&w, T2, &["check", "--once"]));
    assert_eq!(
        state(&w),
        "in_review",
        "the answer is for the review, not the fix session"
    );
    assert_eq!(
        w.state_of(REVIEW),
        "working",
        "the review was started for it"
    );
    assert!(
        w.sessions().iter().all(|one| one["id"] == REVIEW),
        "no fix session: {:?}",
        w.sessions()
    );

    // its start lines name the finding with the answer and the word to settle it
    let start = ok(session(&w, &["review", "self-start", "orders", "167"]));
    let at = start
        .find("debating:")
        .unwrap_or_else(|| panic!("no debating lines: {start}"));
    let lines = &start[at..];
    assert!(lines.contains(F1) && lines.contains(ANSWER), "{lines}");
    assert!(lines.contains("prw review settle"), "{lines}");

    // the verdict settles it; the pass leaves it out, so its fix is in the head: done, nothing to fix, no second pass
    ok(session(
        &w,
        &[
            "review",
            "settle",
            "orders",
            "167",
            F1,
            "agreed",
            "rename it",
        ],
    ));
    assert_eq!(item(&w, F1), "agreed");
    let file = file_of(&start);
    let text = json!({"head": head, "summary": "agreed", "findings": [], "fixed": []});
    std::fs::write(&file, text.to_string()).unwrap();
    ok(session(
        &w,
        &["review", "self-end", "orders", "167", "--file", &file],
    ));
    assert_eq!(item(&w, F1), "done");
    assert_ne!(state(&w), "fixing", "nothing is left to fix");
    session_ends(&w);
    ok(prw(&w, T3, &["check", "--once"]));
    assert_ne!(state(&w), "fixing", "nothing is left to fix");
    assert!(
        w.sessions().iter().all(|one| one["id"] != REVIEW),
        "{:?}",
        w.sessions()
    );
}

#[test]
fn a_pass_that_ends_without_a_verdict_is_not_started_again_and_the_finding_still_holds_the_merge() {
    let (w, head) = found_one();
    ok(prw(
        &w,
        T1,
        &["settled", "orders", "167", F1, "no-change", ANSWER],
    ));
    ok(prw(&w, T2, &["check", "--once"]));
    let start = ok(session(&w, &["review", "self-start", "orders", "167"]));
    let file = file_of(&start);
    let found: Value = json!([{"file": "b.txt", "line": 1, "title": "The cap is 1200 months", "problem": "Same.",
        "fix": "", "severity": "critical", "earlier": F1}]);
    let text = json!({"head": head, "summary": "no word", "findings": found, "fixed": []});
    std::fs::write(&file, text.to_string()).unwrap();
    ok(session(
        &w,
        &["review", "self-end", "orders", "167", "--file", &file],
    ));
    session_ends(&w);
    for now in [T3, T4, T5] {
        ok(prw(&w, now, &["check", "--once"]));
    }
    assert_eq!(item(&w, F1), "debating", "nobody settled it");
    assert!(w.sessions().is_empty(), "no pass again: {:?}", w.sessions());
    assert_ne!(state(&w), "merging");
}
