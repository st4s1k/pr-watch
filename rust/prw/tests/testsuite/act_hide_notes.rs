//! PR Watch hides its own older notes on your PRs as outdated. A note carries a hidden line naming its kind (rebase,
//! progress, lock); at each check only the newest of a kind stays shown, and when the PR merges all of them go. An
//! unmarked comment is never hidden (an old rebase note is known by the start of its words), and one already hidden is
//! not asked again. `prw` runs as a program with the fake gh.
use crate::common;

use common::ghworld::{answer, mine, node, open_prs_with};
use common::gitworld::BRANCH;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_merge": {"on": true}}"#;

fn comment(id: &str, by: &str, minute: u32, body: &str, hidden: bool) -> Value {
    json!({"id": id, "url": format!("u/{id}"), "createdAt": format!("2026-11-05T10:{minute:02}:00Z"),
        "body": body, "isMinimized": hidden, "author": {"login": by, "__typename": "User"}})
}

fn rebase(id: &str, minute: u32) -> Value {
    comment(
        id,
        "me",
        minute,
        "<!-- pr-watch:rebase -->\nRebased on main abc1234: new head def5678 (was 1112223).",
        false,
    )
}

/// What the fake gh was asked to fold away, by node id.
fn hidden(s: &Sandbox) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("minimizeComment"))
        .map(|call| call.rsplit("id=").next().unwrap_or_default().to_string())
        .collect()
}

fn fold() -> Value {
    answer(
        &["api", "graphql"],
        &["minimizeComment"],
        json!({"data": {"minimizeComment": {"minimizedComment": {"isMinimized": true}}}})
            .to_string(),
    )
}

fn check_with(comments: Vec<Value>, merged: bool) -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let (number, mut pr) = mine(167, ("h167", BRANCH, "main"), "clean");
    pr["comments"] = json!({ "nodes": comments });
    pr["merged"] = json!(merged);
    open_prs_with(&s, &[(number, pr)], vec![fold()]);
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    s
}

#[test]
fn of_three_rebase_notes_the_newest_stays_shown_and_two_are_hidden() {
    let s = check_with(
        vec![rebase("IC_1", 1), rebase("IC_2", 2), rebase("IC_3", 3)],
        false,
    );
    assert_eq!(hidden(&s), ["IC_1", "IC_2"]);
}

#[test]
fn each_kind_keeps_its_own_newest_and_only_your_marked_notes_count() {
    let mark = |kind: &str| format!("<!-- pr-watch:{kind} -->\nstep 2 of 6");
    let s = check_with(
        vec![
            comment("IC_1", "me", 1, &mark("progress"), false),
            comment("IC_2", "me", 2, &mark("lock"), false),
            comment("IC_3", "me", 3, &mark("progress"), false),
            comment("IC_4", "ann", 4, &mark("progress"), false),
            comment("IC_5", "me", 5, "Fixed in the next push.", false),
            comment("IC_6", "me", 6, &mark("lock"), false),
            comment(
                "IC_7",
                "me",
                7,
                "Rebased onto #137's new head. The diff is unchanged.",
                false,
            ),
            comment(
                "IC_8",
                "me",
                8,
                "Rebased on main 1a2b3c4: new head 2 (was 1).",
                false,
            ),
        ],
        false,
    );
    // progress: IC_1 goes, IC_3 stays; lock: IC_2 goes, IC_6 stays; the old rebase notes: IC_7 goes, IC_8 stays
    assert_eq!(hidden(&s), ["IC_1", "IC_2", "IC_7"]);
}

#[test]
fn an_old_rebase_note_with_no_marker_is_known_by_the_start_of_its_words() {
    let s = check_with(
        vec![
            comment(
                "IC_1",
                "me",
                1,
                "#152 merged; rebased on main `20b8045`: new head 2 (was 1).",
                false,
            ),
            comment(
                "IC_2",
                "me",
                2,
                "Rebased on #73 `6a8e0a4`: new head 2 (was 1).",
                false,
            ),
            comment("IC_3", "me", 3, "I rebased on main by hand.", false),
            rebase("IC_4", 4),
        ],
        false,
    );
    assert_eq!(hidden(&s), ["IC_1", "IC_2"]);
}

#[test]
fn a_note_already_hidden_is_not_asked_again() {
    let mut old = rebase("IC_1", 1);
    old["isMinimized"] = json!(true);
    let s = check_with(vec![old, rebase("IC_2", 2), rebase("IC_3", 3)], false);
    assert_eq!(hidden(&s), ["IC_2"]);
}

#[test]
fn a_merged_pr_hides_every_marked_note_and_leaves_the_others() {
    let s = check_with(
        vec![
            rebase("IC_1", 1),
            rebase("IC_2", 2),
            comment("IC_3", "me", 3, "Fixed in the next push.", false),
            comment("IC_4", "ann", 4, "Looks good.", false),
        ],
        true,
    );
    assert_eq!(hidden(&s), ["IC_1", "IC_2"]);
}

#[test]
fn another_pr_than_yours_is_left_alone() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let pr = node(
        168,
        "ann",
        "ORD-6 Add the other thing",
        json!({"comments": {"nodes": [rebase("IC_1", 1), rebase("IC_2", 2)]}}),
    );
    open_prs_with(&s, &[(168, pr)], vec![fold()]);
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(hidden(&s).is_empty(), "{:?}", s.gh_calls());
}

#[test]
fn a_pr_that_prw_merges_hides_its_marked_notes() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let (number, mut pr) = mine(167, ("h167", BRANCH, "main"), "clean");
    pr["reviews"] = json!({"nodes": [
        {"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "h167"}},
        {"author": {"login": "ann"}, "state": "APPROVED", "commit": {"oid": "h167"}}]});
    let comments = json!({"data": {"repository": {"pullRequest": {"comments": {"nodes": [
        rebase("IC_1", 1), rebase("IC_2", 2), comment("IC_3", "me", 3, "Fixed in the next push.", false)]}}}}});
    let more = vec![
        fold(),
        answer(&["pr", "merge"], &[], String::new()),
        answer(
            &["api", "graphql"],
            &["comments(last: 100) { nodes { id createdAt body"],
            comments.to_string(),
        ),
    ];
    open_prs_with(&s, &[(number, pr)], more);
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(hidden(&s), ["IC_1", "IC_2"]);
}
