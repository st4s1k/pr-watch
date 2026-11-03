//! The base change the old app made (`gh pr edit <n> --base main`, bin/rebase/basemerged.py): a PR of yours built on a
//! PR of yours that merged into main, with the branch gone, is pointed at main before its own commits are rebased. A
//! base that is still an open PR, or a merged PR of someone else's, is never changed. Parity check of 2026-11-03
//! (dev/specs/rust-parity.md); a write Rust lacks is an ignored test that names the item which builds it.
use crate::common;

use common::ghworld::{answer, mine, open_prs_with};
use common::gitworld::{remote, BRANCH, STACK};
use common::PRW;
use testkit::Sandbox;

const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

fn under(author: &str, state: &str) -> String {
    format!(
        r#"[{{"number": 167, "state": "{state}", "author": {{"login": "{author}"}}, "headRefOid": "h167",
        "baseRefName": "main", "isCrossRepository": false}}]"#
    )
}

/// Your PR 168 on the branch of PR 167, which the fake gh lists as `listed`; the base changes made.
fn base_changes(listed: String) -> Vec<String> {
    let s = Sandbox::new(PRW);
    s.config(ON);
    let remote = remote(&s);
    let stack = remote.stacked(&s);
    remote.main_moves(&s, "c.txt", "from main\n");
    open_prs_with(
        &s,
        &[mine(168, (&stack, STACK, BRANCH), "behind")],
        vec![
            answer(&["pr", "list"], &["--head", BRANCH], listed),
            answer(&["pr", "edit"], &[], String::new()),
        ],
    );
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("pr edit"))
        .collect()
}

#[test]
#[ignore = "gap, item rust-parity-base-change: Rust leaves a PR on the branch of a merged PR"]
fn a_pr_on_the_branch_of_a_merged_pr_of_yours_gets_main_as_its_base() {
    let edits = base_changes(under("me", "MERGED"));
    assert_eq!(edits.len(), 1, "{edits:?}");
    assert!(
        edits[0].contains("168") && edits[0].contains("--base main"),
        "{edits:?}"
    );
}

#[test]
fn a_base_that_is_still_open_or_someone_elses_is_never_changed() {
    assert!(base_changes(under("me", "OPEN")).is_empty());
    assert!(base_changes(under("ann", "MERGED")).is_empty());
}
