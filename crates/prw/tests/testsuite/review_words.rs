//! Review words: what the review says on the debate of a finding and on a report, as `prw` runs with the fake gh and the
//! fake claude (ui/mineitems/mineitems.js and ui/mineopen/mineopen.js show a finding's Already there tag). The gaps of the parity check are in `reviews/private` and `reviews/threads`; these are their edges.
use crate::common;
use crate::common::fixworld::{at, item_state, told, B};
use crate::common::privateworld as private;

use serde_json::json;

const REVIEW: &str = "ORD-5-orders-167-review";

#[test]
fn a_position_said_again_goes_to_you_and_your_session_answers_it_no_more() {
    let w = told();
    assert_eq!(
        at(
            &w,
            B,
            &[
                "settled",
                "orders",
                "167",
                "f1",
                "no-change",
                "Is it needed?"
            ]
        )
        .code,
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
    let answer = at(
        &w,
        B,
        &[
            "settled",
            "orders",
            "167",
            "f1",
            "no-change",
            "One more try",
        ],
    );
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

/// Ends a pass with the findings given and answers its end line and the card.
fn pass_with(findings: Vec<serde_json::Value>) -> (String, serde_json::Value) {
    let (w, remote) = private::world();
    let (_, file) = private::begin(&w, private::T1);
    let end = private::finish(&w, &file, &remote.head, json!({"findings": findings}));
    assert_eq!(end.code, 0, "{}", end.err);
    (end.out, private::card(&w, private::T1))
}

fn point_one(card: &serde_json::Value) -> Vec<serde_json::Value> {
    card["ready"]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["point"] == 1)
        .cloned()
        .collect()
}

#[test]
fn a_finding_already_there_holds_no_ready_to_merge() {
    let (out, card) = pass_with(vec![private::finding("Old", json!({"existing": true}))]);
    assert!(out.contains("0 open finding(s)"), "{out}");
    assert_eq!(card["review"]["findings"][0]["existing"], true, "{card:#}");
    assert!(point_one(&card).is_empty(), "{card:#}");
    assert!(
        !card["merge"].to_string().contains("open finding"),
        "{card:#}"
    );
}

#[test]
fn a_finding_on_a_changed_line_holds_ready_to_merge() {
    let (out, card) = pass_with(vec![private::finding("New", json!({}))]);
    assert!(out.contains("1 open finding(s)"), "{out}");
    assert_eq!(point_one(&card).len(), 1, "{card:#}");
}

#[test]
fn one_of_each_holds_for_the_changed_one_only() {
    let (out, card) = pass_with(vec![
        private::finding("Old", json!({"existing": true})),
        private::finding("New", json!({"line": 2})),
    ]);
    assert!(out.contains("1 open finding(s)"), "{out}");
    let held = point_one(&card);
    assert_eq!(held.len(), 1, "{card:#}");
    assert_eq!(held[0]["n"], 1, "{card:#}");
    assert_eq!(card["review"]["findings"].as_array().unwrap().len(), 2);
}

const F1: &str = "orders-167-f1";

fn column_of(w: &common::World, column: &str, tbl: &str, key: &str) -> String {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let sql = format!("SELECT {column} FROM states WHERE tbl = ?1 AND key LIKE ?2");
    db.query_row(&sql, [tbl, key], |row| row.get(0)).unwrap()
}

fn state_of(w: &common::World, tbl: &str, key: &str) -> String {
    column_of(w, "state", tbl, key)
}

/// A recheck whose session settles the debated finding f1 agreed, then ends naming `found`: its end line and world
/// (the PR's own move is in `debate_unread`).
fn recheck_that_agrees(found: Vec<serde_json::Value>) -> (String, common::World) {
    let (w, remote) = private::world();
    let (_, file) = private::begin(&w, private::T1);
    let first = json!({"findings": [private::finding("Rename it", json!({}))]});
    assert_eq!(private::finish(&w, &file, &remote.head, first).code, 0);
    let job = column_of(&w, "owner_job", "pr", "orders#167");
    let by = format!("session:{job}");
    let debate = [
        "state",
        "item",
        "orders#167",
        F1,
        "debate",
        "--by",
        &by,
        "--job",
        &job,
    ];
    let run = private::prw(&w, private::T2, &debate);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);

    *w.now.borrow_mut() = private::T3.into();
    let (_, file) = private::begin(&w, private::T3);
    let words = [
        "review",
        "settle",
        "orders",
        "167",
        F1,
        "agreed",
        "the fix is in the head",
    ];
    let settled = private::session(&w, &words);
    assert_eq!(settled.code, 0, "{}{}", settled.out, settled.err);
    assert_eq!(state_of(&w, "item", &format!("%{F1}")), "agreed");
    let end = private::finish(&w, &file, &remote.head, json!({"findings": found}));
    assert_eq!(end.code, 0, "{}", end.err);
    (end.out, w)
}

/// The review agrees the fix is in the head it reads and leaves the finding out: it is done, and nothing is to fix.
#[test]
fn a_finding_agreed_in_a_pass_that_leaves_it_out_is_done() {
    let (out, w) = recheck_that_agrees(vec![]);
    assert!(out.ends_with("0 open finding(s)\n"), "{out}");
    assert_eq!(state_of(&w, "item", &format!("%{F1}")), "done");
}

/// The review agrees with the finding and names it again: the fix is still owed, and the end line says which and why.
#[test]
fn a_finding_agreed_in_a_pass_that_names_it_again_stays_open_and_is_named() {
    let again = private::finding("Rename it", json!({"earlier": F1}));
    let (out, w) = recheck_that_agrees(vec![again]);
    assert!(
        out.ends_with(&format!("1 open finding(s): {F1} (Agreed)\n")),
        "{out}"
    );
    assert_eq!(state_of(&w, "item", &format!("%{F1}")), "agreed");
}
