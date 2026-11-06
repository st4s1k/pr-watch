//! Your own checkout of a repo (the repo's `folder`) and PR Watch's push of a PR's branch, end to end with real git on a
//! temp remote: a clean local branch at the pushed-over head follows the push; commits not on GitHub or uncommitted
//! changes in your checkout hold the push, the card says why, and the push goes at the next check once they are gone.
use crate::common;

use common::ghworld::{mine, open_prs_with};
use common::gitworld::{git, kept, picture, remote, send, stage, Remote, BRANCH};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

/// The sandbox with the remote, your clone of it with the PR's branch checked out, PR 167 fixing and a fix staged.
fn world() -> (Sandbox, Remote, std::path::PathBuf) {
    let s = Sandbox::new(PRW);
    let remote = remote(&s);
    let yours = s.home().join("mine");
    git(
        &s,
        &s.home(),
        &[
            "clone",
            "-q",
            remote.dir.to_str().unwrap(),
            yours.to_str().unwrap(),
        ],
    );
    git(&s, &yours, &["checkout", "-q", BRANCH]);
    s.config(
        &json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders", "folder": yours}]})
            .to_string(),
    );
    open_prs_with(
        &s,
        &[mine(167, (&remote.head, BRANCH, "main"), "clean")],
        vec![],
    );
    send(&s, vec![picture(&remote.head, json!({}))]);
    assert_eq!(kept(&s, "orders#167")["state"], "fixing");
    stage(&s, "fix.txt", "the fix\n");
    (s, remote, yours)
}

#[test]
fn a_clean_local_branch_at_the_old_head_follows_the_push() {
    let (s, remote, yours) = world();
    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "pushed");
    let pushed = remote.branch_head(&s);
    assert_ne!(pushed, remote.head);
    assert_eq!(
        git(&s, &yours, &["rev-parse", "HEAD"]),
        pushed,
        "your branch moved"
    );
    assert_eq!(
        git(&s, &yours, &["status", "--porcelain"]),
        "",
        "and nothing of yours was touched"
    );
}

#[test]
fn a_local_branch_that_is_not_at_the_old_head_is_left_alone_after_the_push() {
    let (s, remote, yours) = world();
    // behind the head the push read, on GitHub already: nothing holds the push, and nothing of yours is moved
    git(&s, &yours, &["reset", "-q", "--hard", "HEAD~1"]);
    let older = git(&s, &yours, &["rev-parse", "HEAD"]);
    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "pushed");
    assert_ne!(remote.branch_head(&s), remote.head);
    assert_eq!(git(&s, &yours, &["rev-parse", "HEAD"]), older);
}

#[test]
fn commits_not_on_github_hold_the_push_and_it_goes_once_they_are_gone() {
    let (s, remote, yours) = world();
    git(
        &s,
        &yours,
        &["commit", "-q", "--allow-empty", "-m", "my work"],
    );

    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "held");
    assert_eq!(remote.branch_head(&s), remote.head);
    assert_eq!(kept(&s, "orders#167")["state"], "pushing");
    let says = s.prw(&["cards", "--json"]).json()["cards"][0]["fixPush"]["says"].clone();
    assert!(
        says.as_str()
            .unwrap_or_default()
            .contains("commits not on GitHub"),
        "the card says why: {says}"
    );

    // a check while it is still so pushes nothing
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(remote.branch_head(&s), remote.head);

    // your commit gone, the next check pushes
    git(
        &s,
        &yours,
        &["reset", "-q", "--hard", &format!("origin/{BRANCH}")],
    );
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_ne!(remote.branch_head(&s), remote.head, "pushed at the check");
}

#[test]
fn uncommitted_changes_in_your_checkout_of_the_branch_hold_the_push() {
    let (s, remote, yours) = world();
    std::fs::write(yours.join("b.txt"), "changed by hand\n").unwrap();

    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "held");
    assert_eq!(remote.branch_head(&s), remote.head);
    let says = s.prw(&["cards", "--json"]).json()["cards"][0]["fixPush"]["says"].clone();
    assert!(
        says.as_str()
            .unwrap_or_default()
            .contains("uncommitted changes"),
        "{says}"
    );
}
