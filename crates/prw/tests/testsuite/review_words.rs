//! Review words: what the review says on the debate of a finding and on a report, as `prw` runs with the fake gh and the
//! fake claude. The gaps of the parity check are in `parity_reviews_b` and `parity_reviews_c`; these are their edges.
use crate::common;
use crate::common::fixworld::{at, item_state, told, B};
use crate::common::privateworld as private;

use serde_json::json;

const REVIEW: &str = "ORD-5-orders-167-review";

#[test]
fn a_position_said_again_goes_to_you_and_your_session_answers_it_no_more() {
    let w = told();
    assert_eq!(
        at(&w, B, &["reply", "orders", "167", "f1", "Is it needed?"]).code,
        0
    );
    let round = |review: &str, session: &str| {
        let words = [
            "review", "settle", "orders", "167", "f1", "round", review, session,
        ];
        w.run(&[("PR_WATCH_BACKGROUND", REVIEW)], "", &words)
    };
    assert_eq!(round("Rename it", "It is needed later").code, 0);
    assert_eq!(
        item_state(&w, "f1"),
        "debating",
        "a new position is a round"
    );
    let again = round("rename  IT!", "Not needed at all");
    assert_eq!(again.code, 0, "{}", again.err);
    assert_eq!(
        item_state(&w, "f1"),
        "your_call",
        "the review said it again"
    );
    let answer = at(&w, B, &["reply", "orders", "167", "f1", "One more try"]);
    assert_eq!(answer.code, 1, "{}", answer.out);
    assert!(answer.err.contains("went to you"), "{}", answer.err);
    let verdict = w.run(
        &[("PR_WATCH_BACKGROUND", REVIEW)],
        "",
        &[
            "review",
            "settle",
            "orders",
            "167",
            "f1",
            "agreed",
            "rename it",
        ],
    );
    assert_eq!(
        verdict.code, 1,
        "a finding that went to you takes no verdict"
    );
    assert_eq!(item_state(&w, "f1"), "your_call");
}

#[test]
fn a_report_from_a_terminal_tells_no_story_session() {
    let w = private::world().0;
    let (_, _) = private::begin(&w, private::T1);
    let folder = w.folder("plan");
    let args = [
        "--repo",
        "orders",
        "--ticket",
        "ORD-5",
        "--folder",
        folder.to_str().unwrap(),
    ];
    w.start("plan-t", "plan", &args);
    let said = w.run(
        &[],
        "",
        &["report", "a refused command", "--pr", "orders", "167"],
    );
    assert_eq!(said.code, 0, "{}", said.err);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let heard = std::fs::read_to_string(w.log("plan-t")).unwrap_or_default();
    assert!(
        !heard.contains("reported"),
        "a report from you stays a record: {heard}"
    );
}

#[test]
fn a_criterion_partly_met_with_no_finding_about_it_refuses_the_file() {
    let (w, remote) = private::world();
    let (_, file) = private::begin(&w, private::T1);
    let acs = json!([{"ac": "AC 1", "says": "A cap is refused", "verdict": "partly"}]);
    let end = private::finish(&w, &file, &remote.head, json!({"acs": acs}));
    assert_eq!(end.code, 1, "{}", end.out);
    assert!(end.err.contains("AC 1 is partly"), "{}", end.err);
}

#[test]
fn a_recheck_writes_only_the_rows_its_change_touches_and_the_others_stay() {
    let (w, remote) = private::world();
    let (_, file) = private::begin(&w, private::T1);
    let row = |ac: &str, verdict: &str| json!({"ac": ac, "says": format!("criterion {ac}"), "verdict": verdict});
    let first = json!({"acs": [row("1", "met"), row("2", "out of scope")],
        "acs_from": "Acceptance criteria", "acs_key": "ORD-5", "acs_numbered": true});
    assert_eq!(private::finish(&w, &file, &remote.head, first).code, 0);
    private::session_ends(&w);
    let pushed = remote.teammate_pushes(&w.s);
    private::github(&w, &pushed, common::gitworld::TITLE);
    private::check(&w, private::T2);
    let (start, file) = private::begin(&w, private::T3);
    assert!(
        start.contains("AC 1 met criterion 1") && start.contains("AC 2 out of scope"),
        "{start}"
    );
    let again = json!({"acs": [row("1", "missed")], "findings": [private::finding("AC 1 not met", json!({"ac": "AC 1"}))]});
    assert_eq!(private::finish(&w, &file, &pushed, again).code, 0);
    let review = private::card(&w, private::T3)["review"].clone();
    let shown: Vec<(&str, &str)> = review["acs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["ac"].as_str().unwrap(), r["verdict"].as_str().unwrap()))
        .collect();
    assert_eq!(shown, [("1", "missed"), ("2", "out of scope")], "{review}");
    assert_eq!(
        review["acs_from"], "Acceptance criteria",
        "a recheck never renames the heading"
    );
}
