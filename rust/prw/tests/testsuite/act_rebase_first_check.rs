//! The rebase at a PR's first check: GitHub says CLEAN (its answer is lazy), the trial merge in prw's own clone says the
//! PR is behind main, so the check rebases it and pushes it with a lease on the head it read, as the old app did. A
//! teammate's push after prw read the head refuses the push and changes nothing.
use crate::common;

use common::ghworld::{mine, open_prs};
use common::gitworld::{git, remote, BRANCH};
use common::PRW;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

fn refs(s: &Sandbox, dir: &std::path::Path) -> String {
    git(
        s,
        dir,
        &["for-each-ref", "--format=%(refname) %(objectname)"],
    )
}

fn actions(s: &Sandbox) -> String {
    std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
}

#[test]
fn a_pr_behind_main_that_github_calls_clean_is_rebased_and_pushed_at_the_first_check() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let remote = remote(&s);
    let main = remote.main_moves(&s, "c.txt", "from main\n");
    open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);

    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);

    assert_ne!(remote.branch_head(&s), remote.head);
    assert_eq!(remote.commits_over(&s, "main", BRANCH), 1);
    assert_eq!(remote.head_of(&s, "main"), main, "main is never moved");
    assert!(actions(&s).contains("orders#167: rebased"));
}

#[test]
fn a_teammates_push_after_prw_read_the_head_refuses_the_first_checks_rebase() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let remote = remote(&s);
    remote.main_moves(&s, "c.txt", "from main\n");
    open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
    let theirs = remote.teammate_pushes(&s);
    let before = refs(&s, &remote.dir);

    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);

    assert_eq!(
        remote.branch_head(&s),
        theirs,
        "their commit is still the head"
    );
    assert_eq!(refs(&s, &remote.dir), before, "nothing was pushed");
    let log = actions(&s);
    assert!(log.contains("orders#167: rebase lease lost"), "{log}");
    assert!(!log.contains("orders#167: rebased"), "{log}");
}
