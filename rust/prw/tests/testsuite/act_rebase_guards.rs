//! The guards the old app put round an automatic rebase and its force push, run against `prw` with real git on a temp
//! bare remote: a branch with someone else's commits, a check outside the working hours, gh logged in as someone else,
//! unpushed or unsaved work in your own checkout, and the repo's check command. Parity check of 2026-11-03
//! (dev/specs/rust-parity.md).
use crate::common;

use common::ghworld::{answer, mine, open_prs_with};
use common::gitworld::{git, remote, BRANCH};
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
    let mut answers = more;
    // the head of main as GitHub says it: a skip is tried again only when it or the PR's head moves
    answers.push(answer(
        &["api", "repos/acme/orders/branches/main"],
        &[],
        "mainsha1234\n".into(),
    ));
    open_prs_with(
        s,
        &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
        answers,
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
fn nothing_is_pushed_while_gh_is_logged_in_as_someone_else() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let other = answer(&["api", "user"], &[], "mallory\n".into());
    let (remote, before) = behind(&s, vec![other]);
    assert!(!pushed(&s, &remote, &before));
}

/// The cards of `prw cards --json`: the first one's rebase result.
fn result(s: &Sandbox) -> serde_json::Value {
    s.prw(&["cards", "--json"]).json()["cards"][0]["rebase"].clone()
}

#[test]
fn a_skipped_rebase_says_so_on_the_card_and_is_not_tried_again_at_this_head() {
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
    let card = result(&s);
    assert_eq!(card["state"], "skipped", "{card}");
    assert_eq!(card["text"], "not rebased: the branch has commits by bob");
    // main and the head are the same: the commits are not read again
    assert!(!pushed(&s, &remote, &before));
    let reads = s
        .gh_calls()
        .iter()
        .filter(|call| call.join(" ").contains("pulls/167/commits"))
        .count();
    assert_eq!(reads, 1, "the commits were read once");
}

#[test]
fn inside_the_working_hours_it_is_rebased() {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "auto_rebase": {"on": true},
        "working_hours": {"on": true, "from": "08:00", "to": "23:00"}}"#,
    );
    let (remote, before) = behind(&s, vec![]);
    assert!(pushed(&s, &remote, &before));
}

/// Your own clone of the remote with the PR's branch checked out, as `repos[].folder`, and `extra` for the repo.
fn with_your_checkout(
    s: &Sandbox,
    remote: &common::gitworld::Remote,
    extra: serde_json::Value,
) -> std::path::PathBuf {
    let yours = s.home().join("mine");
    git(
        s,
        &s.home(),
        &[
            "clone",
            "-q",
            remote.dir.to_str().unwrap(),
            yours.to_str().unwrap(),
        ],
    );
    git(s, &yours, &["checkout", "-q", BRANCH]);
    let mut repo = json!({"repo": "acme/orders", "name": "orders", "folder": yours});
    for (name, value) in extra.as_object().into_iter().flatten() {
        repo[name] = value.clone();
    }
    s.config(&json!({"me": "me", "repos": [repo], "auto_rebase": {"on": true}}).to_string());
    yours
}

#[test]
fn unpushed_commits_in_your_own_checkout_stop_the_rebase_and_the_card_says_why() {
    let s = Sandbox::new(PRW);
    let (remote, before) = behind(&s, vec![]);
    let yours = with_your_checkout(&s, &remote, json!({}));
    std::fs::write(yours.join("local.txt"), "mine\n").unwrap();
    git(&s, &yours, &["add", "local.txt"]);
    git(&s, &yours, &["commit", "-q", "-m", "local work"]);
    assert!(!pushed(&s, &remote, &before));
    let card = result(&s);
    assert_eq!(card["state"], "skipped", "{card}");
    assert!(
        card["text"]
            .as_str()
            .is_some_and(|text| text.starts_with("not rebased: your local branch")
                && text.contains("has commits not on GitHub")),
        "{card}"
    );
}

#[test]
fn uncommitted_changes_in_your_own_checkout_stop_the_rebase() {
    let s = Sandbox::new(PRW);
    let (remote, before) = behind(&s, vec![]);
    let yours = with_your_checkout(&s, &remote, json!({}));
    std::fs::write(yours.join("b.txt"), "edited\n").unwrap();
    assert!(!pushed(&s, &remote, &before));
    assert!(result(&s)["text"]
        .as_str()
        .is_some_and(|text| text.contains("uncommitted changes")));
}

#[test]
fn a_clean_checkout_of_yours_does_not_stop_the_rebase_and_follows_it() {
    let s = Sandbox::new(PRW);
    let (remote, before) = behind(&s, vec![]);
    let yours = with_your_checkout(&s, &remote, json!({}));
    assert!(pushed(&s, &remote, &before));
    assert_eq!(
        git(&s, &yours, &["rev-parse", "HEAD"]),
        remote.branch_head(&s)
    );
}

#[test]
fn a_failing_check_command_stops_the_push_and_keeps_its_last_lines() {
    let s = Sandbox::new(PRW);
    let (remote, before) = behind(&s, vec![]);
    with_your_checkout(
        &s,
        &remote,
        json!({"auto_rebase": {"check": "echo the tests broke >&2; exit 3"}}),
    );
    assert!(!pushed(&s, &remote, &before));
    let card = result(&s);
    assert_eq!(card["state"], "skipped", "{card}");
    assert!(
        card["text"]
            .as_str()
            .is_some_and(|text| text.contains("the check failed (echo the tests broke")),
        "{card}"
    );
    assert!(
        card["detail"]
            .as_str()
            .is_some_and(|lines| lines.contains("the tests broke")),
        "{card}"
    );
}

#[test]
fn a_passing_check_command_runs_in_the_worktree_and_lets_the_push_go() {
    let s = Sandbox::new(PRW);
    let (remote, before) = behind(&s, vec![]);
    // it sees the rebased branch: main's file is there
    with_your_checkout(
        &s,
        &remote,
        json!({"auto_rebase": {"check": "test -f c.txt"}}),
    );
    assert!(pushed(&s, &remote, &before));
}
