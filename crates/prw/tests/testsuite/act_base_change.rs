//! The base change the old app made (`gh pr edit <n> --base main`, bin/rebase/basemerged.py): a PR of yours built on a
//! PR of yours that merged into main, with the branch gone, is pointed at main before its own commits are rebased. A
//! base that is still an open PR, or a merged PR of someone else's, is never changed (the branch may live on after the squash merge). Parity check of 2026-11-03
//! (dev/specs/rust-parity.md); a write Rust lacks is an ignored test that names the item which builds it.
use crate::common;

use common::ghworld::{answer, mine, open_prs_with};
use common::gitworld::{git, remote, BRANCH, STACK};
use common::PRW;
use testkit::Sandbox;

const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

/// The fake gh's list of the PRs from PR 167's branch: `author`'s PR 167, in `state`, with its last head.
fn under(author: &str, state: &str, head: &str) -> String {
    format!(
        r#"[{{"number": 167, "state": "{state}", "author": {{"login": "{author}"}}, "headRefOid": "{head}",
        "baseRefName": "main", "isCrossRepository": false}}]"#
    )
}

/// What the app wrote to GitHub for your PR 168, built on the branch of PR 167 (listed by the fake gh as `listed`,
/// its branch deleted from origin when `deleted`): the base changes, the comments, and the commits the PR has over main.
fn writes(listed: impl Fn(&str) -> String, deleted: bool) -> (Vec<String>, Vec<String>, String) {
    writes_in(listed, deleted, "behind")
}

/// The same for a PR GitHub calls `merge`: `behind` or `conflict` (a deleted base makes GitHub say DIRTY).
fn writes_in(
    listed: impl Fn(&str) -> String,
    deleted: bool,
    merge: &str,
) -> (Vec<String>, Vec<String>, String) {
    let s = Sandbox::new(PRW);
    s.config(ON);
    let remote = remote(&s);
    let stack = remote.stacked(&s);
    remote.main_moves(&s, "c.txt", "from main\n");
    if deleted {
        git(&s, &remote.dir, &["branch", "-D", BRANCH]);
    }
    open_prs_with(
        &s,
        &[mine(168, (&stack, STACK, BRANCH), merge)],
        vec![
            answer(&["pr", "list"], &["--head", BRANCH], listed(&remote.head)),
            answer(&["pr", "edit"], &[], String::new()),
            answer(
                &["api", "-X", "POST"],
                &["issues/168/comments"],
                "{}".into(),
            ),
        ],
    );
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let calls: Vec<String> = s.gh_calls().iter().map(|call| call.join(" ")).collect();
    let with = |word: &str| -> Vec<String> {
        calls
            .iter()
            .filter(|call| call.contains(word))
            .cloned()
            .collect()
    };
    let over = git(
        &s,
        &remote.dir,
        &["rev-list", "--count", &format!("main..{STACK}")],
    );
    (with("pr edit"), with("issues/168/comments"), over)
}

#[test]
fn a_pr_on_the_deleted_branch_of_a_merged_pr_of_yours_gets_main_as_its_base() {
    let (edits, comments, over) = writes(|head| under("me", "MERGED", head), true);
    assert_eq!(edits.len(), 1, "{edits:?}");
    assert!(
        edits[0].contains("168") && edits[0].contains("--base main"),
        "{edits:?}"
    );
    // only its own commit moved onto main, and one comment says so
    assert_eq!(over, "1");
    assert_eq!(comments.len(), 1, "{comments:?}");
    assert!(
        comments[0].contains("#167 merged; rebased on main"),
        "{comments:?}"
    );
}

#[test]
fn a_pr_in_conflicts_on_the_deleted_branch_of_a_merged_pr_of_yours_is_moved_onto_main() {
    let (edits, comments, over) = writes_in(|head| under("me", "MERGED", head), true, "conflict");
    assert_eq!(edits.len(), 1, "{edits:?}");
    assert!(edits[0].contains("--base main"), "{edits:?}");
    // only its own commit moved onto main, and one comment says so
    assert_eq!(over, "1");
    assert_eq!(comments.len(), 1, "{comments:?}");
    assert!(
        comments[0].contains("#167 merged; rebased on main"),
        "{comments:?}"
    );
}

#[test]
fn a_base_that_is_still_open_someone_elses_is_never_changed() {
    assert!(writes(|head| under("me", "OPEN", head), true).0.is_empty());
    assert!(writes(|head| under("ann", "MERGED", head), true)
        .0
        .is_empty());
}

#[test]
fn a_base_branch_that_survives_the_merge_is_retargeted_too() {
    let (edits, comments, over) = writes(|head| under("me", "MERGED", head), false);
    assert_eq!(edits.len(), 1, "{edits:?}");
    assert!(edits[0].contains("--base main"), "{edits:?}");
    assert_eq!(over, "1");
    assert_eq!(comments.len(), 1, "{comments:?}");
}

#[test]
fn a_rebase_that_is_not_under_a_merged_pr_gets_one_comment_too() {
    let s = Sandbox::new(PRW);
    s.config(ON);
    let remote = remote(&s);
    remote.main_moves(&s, "c.txt", "from main\n");
    open_prs_with(
        &s,
        &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
        vec![answer(
            &["api", "-X", "POST"],
            &["issues/167/comments"],
            "{}".into(),
        )],
    );
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let comments: Vec<String> = s
        .gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("issues/167/comments"))
        .collect();
    assert_eq!(comments.len(), 1, "{comments:?}");
    assert!(comments[0].contains("Rebased on main"), "{comments:?}");
}
