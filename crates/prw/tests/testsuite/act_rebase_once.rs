//! A rebase says so once. The push of a rebase leaves the kept picture level with main, so a review that ends right
//! after it does not send the PR back to Behind main for a second rebase; and a rebase that replays nothing (the head
//! does not move) pushes nothing and posts nothing.
use crate::common;

use common::ghworld::{answer, mine, open_prs_with};
use common::gitworld::{kept, remote, BRANCH};
use common::PRW;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

fn post() -> serde_json::Value {
    answer(
        &["api", "-X", "POST"],
        &["issues/167/comments"],
        "{}".into(),
    )
}

fn notes(s: &Sandbox) -> usize {
    s.gh_calls()
        .iter()
        .filter(|call| call.join(" ").contains("issues/167/comments"))
        .count()
}

#[test]
fn a_review_that_ends_after_a_rebase_does_not_send_the_pr_back_to_behind_main() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let remote = remote(&s);
    remote.main_moves(&s, "c.txt", "from main\n");
    open_prs_with(
        &s,
        &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
        vec![post()],
    );
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let row = kept(&s, "orders#167");
    assert_eq!(row["state"], "in_review");
    let job = row["job"].as_str().expect("the review's job").to_string();

    // the review ends before the next check reads GitHub
    let end = s.prw(&[
        "state",
        "done",
        "orders#167",
        "nothing",
        "--job",
        &job,
        "--json",
    ]);
    assert_eq!(end.code, 0, "{}", end.err);
    assert_ne!(kept(&s, "orders#167")["state"], "behind_main");
    assert_eq!(notes(&s), 1);
}

#[test]
fn a_rebase_that_replays_nothing_pushes_nothing_and_says_nothing() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let remote = remote(&s);
    // GitHub still says behind, but the branch already sits on main's head
    open_prs_with(
        &s,
        &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
        vec![post()],
    );
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(remote.branch_head(&s), remote.head);
    assert_eq!(notes(&s), 0);
    let log =
        std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default();
    assert!(!log.contains("orders#167: rebased"), "{log}");
    assert_ne!(kept(&s, "orders#167")["state"], "behind_main");
}

#[test]
fn the_rebase_note_carries_the_hidden_marker_line_and_nothing_else_of_pr_watch() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let remote = remote(&s);
    remote.main_moves(&s, "c.txt", "from main\n");
    open_prs_with(
        &s,
        &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
        vec![post()],
    );
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let note: Vec<String> = s
        .gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("issues/167/comments"))
        .collect();
    assert_eq!(note.len(), 1, "{note:?}");
    assert!(
        note[0].contains("body=<!-- pr-watch:rebase -->\nRebased on main"),
        "{note:?}"
    );
    assert!(!note[0].to_lowercase().contains("pr watch"), "{note:?}");
}
