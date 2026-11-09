//! Parity check, part 2, the reviews group, part b: the private review of your own PR (what its session writes and is
//! told, when it goes out of date, who hears its report). `prw` runs as a program with real git on a temp remote, the
//! fake gh and the fake claude.
use crate::common;

use common::gitworld::TITLE;
use common::privateworld::*;
use common::wait;
use serde_json::json;

#[test]
fn the_private_review_keeps_the_ticket_criterion_by_criterion() {
    let (w, remote) = world();
    let (_, file) = begin(&w, T1);
    let acs = json!([
        {"ac": "1", "says": "A cap is refused", "verdict": "met", "file": "b.txt", "line": 1},
        {"ac": "2", "says": "The empty cap too", "verdict": "partly", "file": "b.txt", "line": 2}]);
    let found = json!([finding(
        "AC 2 not met: the empty cap is accepted",
        json!({"ac": "2"})
    )]);
    let end = finish(
        &w,
        &file,
        &remote.head,
        json!({"acs": acs, "findings": found}),
    );
    assert_eq!(end.code, 0, "{}", end.err);
    let review = card(&w, T2)["review"].clone();
    assert_eq!(
        review["acs"].as_array().map(Vec::len),
        Some(2),
        "the card's review holds the criteria: {review}"
    );
    assert_eq!(
        review["findings"][0]["ac"], "2",
        "the finding names its criterion"
    );
    assert_eq!(review["findings"][0]["severity"], "critical");
}

#[test]
fn a_title_of_twelve_words_is_kept_whole_and_findings_get_the_next_ids() {
    let (w, remote) = world();
    let (start, file) = begin(&w, T1);
    assert!(start.contains("earlier findings: none"), "{start}");
    let long = "The retry never stops on a bad request and the queue grows without any end";
    let found = json!([
        finding(long, json!({})),
        finding(
            "Drop the dead line",
            json!({"line": 2, "severity": "minor"})
        ),
        finding("A third thing", json!({"line": 3})),
    ]);
    assert_eq!(
        finish(&w, &file, &remote.head, json!({"findings": found})).code,
        0
    );
    let shown = card(&w, T2)["review"]["findings"].clone();
    let ids: Vec<&str> = shown
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        ["orders-167-f1", "orders-167-f2", "orders-167-f3"],
        "{shown}"
    );
    assert_eq!(
        shown[0]["title"], long,
        "not cut to 8 words, as the old app"
    );
}

#[test]
fn a_finding_whose_fix_only_narrows_the_problem_is_refused() {
    let (w, remote) = world();
    let (_, file) = begin(&w, T1);
    let found = json!([finding("Narrow fix", json!({"closes": false}))]);
    let end = finish(&w, &file, &remote.head, json!({"findings": found}));
    assert_eq!(end.code, 1, "refused with why: {} {}", end.out, end.err);
    assert!(end.err.contains("narrows"), "{}", end.err);
}

#[test]
fn an_edited_title_marks_the_private_review_out_of_date() {
    let (w, remote) = world();
    let (_, file) = begin(&w, T1);
    assert_eq!(finish(&w, &file, &remote.head, json!({})).code, 0);
    session_ends(&w);
    check(&w, T2);
    assert_eq!(card(&w, T2)["current"], true, "reviewed at its head");
    github(&w, &remote.head, "ORD-5 Add the thing, with a flag");
    check(&w, T3);
    let after = card(&w, T3);
    assert_eq!(
        after["current"], false,
        "the title changed since the review: {after}"
    );
}

#[test]
fn a_recheck_is_told_what_changed_since_the_last_review() {
    let (w, remote) = world();
    let (_, file) = begin(&w, T1);
    assert_eq!(finish(&w, &file, &remote.head, json!({})).code, 0);
    session_ends(&w);
    let pushed = remote.teammate_pushes(&w.s);
    github(&w, &pushed, TITLE);
    check(&w, T2);
    let (start, _) = begin(&w, T3);
    assert!(
        start.contains(&remote.head[..7]),
        "a recheck is told the head it reads since ({}): {start}",
        &remote.head[..7]
    );
}

#[test]
fn a_report_of_a_private_review_reaches_the_story_s_session() {
    let (w, _) = world();
    let (_, _) = begin(&w, T1);
    let folder = w.folder("plan");
    let plan = w.start(
        "plan-b",
        "plan",
        &[
            "--repo",
            "orders",
            "--ticket",
            "ORD-5",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    let id = plan["id"].as_str().unwrap().to_string();
    let run = session(
        &w,
        &[
            "report",
            "the refused command broke the review",
            "--pr",
            "orders",
            "167",
        ],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    let heard = || std::fs::read_to_string(w.log("plan-b")).unwrap_or_default();
    assert!(
        wait(|| heard().contains("reported")),
        "{id} hears one line: ORD-5 review of #167 reported: ...; it heard {:?}",
        heard()
    );
}
