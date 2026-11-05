//! A rebase whose checkout holds unsaved changes left from an earlier session stops at once: the PR is in Your call
//! with the reason (Keep or Throw away is on its card), one line in the actions log, and no second try for the same
//! heads. `prw` as a program with real git on a temp remote.
use crate::common;

use common::ghworld::{answer, mine, open_prs_with};
use common::gitworld::{kept, remote, BRANCH};
use common::PRW;
use std::path::PathBuf;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
const WHY: &str = "Unsaved changes left from an earlier session";

/// PR 167 behind main, its checkout behind the PR's head with an unsaved file; one check has run.
fn dirty_and_behind() -> (Sandbox, PathBuf) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let remote = remote(&s);
    open_prs_with(
        &s,
        &[mine(167, (&remote.head, BRANCH, "main"), "clean")],
        vec![],
    );
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    let run = s.prw(&["checkout", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let folder = PathBuf::from(run.out.trim());
    std::fs::write(folder.join("b.txt"), "my fix\n").unwrap();
    let theirs = remote.teammate_pushes(&s);
    remote.main_moves(&s, "c.txt", "from main\n");
    open_prs_with(
        &s,
        &[mine(167, (&theirs, BRANCH, "main"), "behind")],
        vec![answer(
            &["api", "-X", "POST"],
            &["issues/167/comments"],
            "{}".into(),
        )],
    );
    (s, folder)
}

fn actions(s: &Sandbox) -> String {
    std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
}

fn warnings(s: &Sandbox) -> usize {
    actions(s).matches(WHY).count()
}

#[test]
fn unsaved_changes_left_in_the_checkout_put_the_rebase_in_your_call_at_once() {
    let (s, _) = dirty_and_behind();
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let pr = kept(&s, "orders#167");
    assert_eq!(pr["state"], "your_call", "{pr} {}", actions(&s));
    let why = pr["why"].as_str().unwrap();
    assert!(why.contains(WHY), "{why}");
    assert_eq!(warnings(&s), 1, "{}", actions(&s));
}

#[test]
fn the_next_checks_do_not_try_the_same_heads_again() {
    let (s, _) = dirty_and_behind();
    for _ in 0..3 {
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
    }
    assert_eq!(kept(&s, "orders#167")["state"], "your_call");
    assert_eq!(warnings(&s), 1, "{}", actions(&s));
}

#[test]
fn a_throw_away_and_a_move_on_let_the_next_try_run() {
    let (s, folder) = dirty_and_behind();
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(kept(&s, "orders#167")["state"], "your_call");
    let thrown = s.prw(&["checkout-throw", "orders", "167"]);
    assert_eq!(thrown.code, 0, "{}", thrown.err);
    assert_eq!(
        std::fs::read_to_string(folder.join("b.txt")).unwrap(),
        "the thing\n"
    );
    let moved = s.prw(&[
        "state",
        "move",
        "pr",
        "orders#167",
        "review_again",
        "--by",
        "you",
    ]);
    assert_eq!(moved.code, 0, "{}", moved.err);
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    let pr = kept(&s, "orders#167");
    assert_ne!(pr["state"], "your_call", "{pr} {}", actions(&s));
    assert_eq!(warnings(&s), 1, "{}", actions(&s));
}
