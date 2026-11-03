//! The guards the old app put round an automatic rebase and its force push, run against `prw` with real git on a temp
//! bare remote: a branch with someone else's commits, a check outside the working hours, gh logged in as someone else.
//! Parity check of 2026-11-03 (dev/specs/rust-parity.md). A guard Rust lacks is an ignored test that names the item
//! which builds it.
use crate::common;

use common::ghworld::{answer, mine, open_prs_with};
use common::gitworld::{remote, BRANCH};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

/// A PR of yours behind main, whose remote branch is `remote.head`; `more` are extra answers of the fake gh. Returns
/// the remote and the refs before the check.
fn behind(s: &Sandbox, more: Vec<serde_json::Value>) -> (common::gitworld::Remote, String) {
    let remote = remote(s);
    remote.main_moves(s, "c.txt", "from main\n");
    open_prs_with(
        s,
        &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
        more,
    );
    let before = remote.branch_head(s);
    (remote, before)
}

fn pushed(s: &Sandbox, remote: &common::gitworld::Remote, before: &str) -> bool {
    let run = s.prw_with(
        &[
            ("PRW_NOW", "2026-11-02T22:00:00Z"),
            ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ],
        "",
        &["check", "--once"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    remote.branch_head(s) != before
}

#[test]
#[ignore = "gap, item rust-parity-rebase-guards: Rust rebases and force-pushes a branch with someone else's commits"]
fn a_branch_with_someone_elses_commits_is_not_rebased() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let theirs = answer(
        &["api", "repos/acme/orders/pulls/167/commits?per_page=100"],
        &[],
        json!([{"author": {"login": "me"}, "commit": {"author": {"email": "me@example.test"}}},
            {"author": {"login": "bob"}, "commit": {"author": {"email": "bob@example.test"}}}])
        .to_string(),
    );
    let (remote, before) = behind(&s, vec![theirs]);
    assert!(!pushed(&s, &remote, &before));
}

#[test]
#[ignore = "gap, item rust-parity-rebase-guards: Rust rebases and force-pushes outside the working hours"]
fn nothing_is_rebased_outside_the_working_hours() {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "auto_rebase": {"on": true},
        "working_hours": {"on": true, "from": "08:00", "to": "19:00"}}"#,
    );
    let (remote, before) = behind(&s, vec![]);
    assert!(!pushed(&s, &remote, &before));
}

#[test]
#[ignore = "gap, item rust-parity-rebase-guards: Rust force-pushes while gh is logged in as someone else"]
fn nothing_is_pushed_while_gh_is_logged_in_as_someone_else() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let other = answer(&["api", "user"], &[], "mallory\n".into());
    let (remote, before) = behind(&s, vec![other]);
    assert!(!pushed(&s, &remote, &before));
}
