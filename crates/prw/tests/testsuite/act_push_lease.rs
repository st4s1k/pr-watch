//! The act of a git push with a lease, on its own: `prw` run as a program with real git on a temp bare remote. The
//! staged fix is folded into the PR's one commit and pushed with --force-with-lease on the head its owner read; a
//! teammate's push first refuses it, and the remote stays as it was.
use crate::common;

use common::ghworld::{answer, thread_quiet};
use common::gitworld::{git, kept, picture, remote, send, stage, TITLE};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn refs(s: &Sandbox, dir: &std::path::Path) -> String {
    git(
        s,
        dir,
        &["for-each-ref", "--format=%(refname) %(objectname)"],
    )
}

#[test]
fn a_staged_fix_is_pushed_with_a_lease_on_the_head_its_owner_read() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let remote = remote(&s);
    send(&s, vec![picture(&remote.head, json!({}))]);
    assert_eq!(kept(&s, "orders#167")["state"], "fixing");
    stage(&s, "fix.txt", "the fix\n");

    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "pushed");

    // one commit over main, its message kept, the fix in it, and it is not the head that was read
    assert_ne!(remote.branch_head(&s), remote.head);
    assert_eq!(remote.over_main(&s), (1, TITLE.to_string()));
    assert_eq!(remote.file(&s, "fix.txt"), "the fix");
    assert_eq!(remote.file(&s, "b.txt"), "the thing");
    assert_eq!(kept(&s, "orders#167")["state"], "in_review");
}

#[test]
fn a_teammates_push_first_refuses_the_lease_and_nothing_else_is_pushed() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let remote = remote(&s);
    send(&s, vec![picture(&remote.head, json!({}))]);
    stage(&s, "fix.txt", "the fix\n");
    let theirs = remote.teammate_pushes(&s);
    let before = refs(&s, &remote.dir);

    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "lease_lost");

    assert_eq!(
        remote.branch_head(&s),
        theirs,
        "the teammate's commit is still the head"
    );
    assert_eq!(refs(&s, &remote.dir), before, "nothing else was pushed");
    assert_eq!(remote.over_main(&s).0, 2);
    assert_eq!(kept(&s, "orders#167")["state"], "in_review");
    let none = git(&s, &remote.dir, &["ls-tree", "--name-only", &theirs]);
    assert!(!none.contains("fix.txt"), "{none}");
    // the card says so, until the next check reads the teammate's head
    let card = s.prw(&["cards", "--json"]).json()["cards"][0].clone();
    assert_eq!(
        card["fixPush"]["line"]["text"], "not pushed: pushed meanwhile",
        "{}",
        card["fixPush"]
    );
}

#[test]
fn a_push_that_went_through_does_not_say_pushed_meanwhile() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let remote = remote(&s);
    send(&s, vec![picture(&remote.head, json!({}))]);
    stage(&s, "fix.txt", "the fix\n");
    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.json()["outcome"], "pushed");
    let card = s.prw(&["cards", "--json"]).json()["cards"][0].clone();
    assert_ne!(
        card["fixPush"]["line"]["text"],
        "not pushed: pushed meanwhile"
    );
}

#[test]
fn a_staged_fix_on_a_branch_diverged_from_origin_pushes_nothing_and_keeps_the_reply() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(
        &json!({"answers": [
            thread_quiet(),
            answer(&["api", "graphql"], &["addPullRequestReviewThreadReply"], "{}".into()),
        ]})
        .to_string(),
    );
    let remote = remote(&s);
    send(&s, vec![picture(&remote.head, json!({}))]);
    let said = s.prw(&["reply", "orders", "167", "t-1", "Fixed: renamed it."]);
    assert_eq!(said.code, 0, "{}", said.err);
    stage(&s, "fix.txt", "the fix\n");
    // the app's own rebase push: origin moved and the picture read it
    let theirs = remote.teammate_pushes(&s);
    send(&s, vec![picture(&theirs, json!({}))]);

    let run = s.prw(&["fixes-staged", "orders", "167"]);
    assert_ne!(run.code, 0, "{}", run.out);
    assert!(run.err.contains("diverged"), "{}", run.err);
    assert!(run.err.contains("origin/"), "{}", run.err);
    assert_eq!(remote.branch_head(&s), theirs);
    let posted = s
        .gh_calls()
        .iter()
        .any(|call| call.join(" ").contains("addPullRequestReviewThreadReply"));
    assert!(!posted, "the reply stays unposted");
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    let again = s
        .gh_calls()
        .iter()
        .any(|call| call.join(" ").contains("addPullRequestReviewThreadReply"));
    assert!(!again, "and is not due");
    let card = s.prw(&["cards", "--json"]).json()["cards"][0].clone();
    assert_ne!(
        card["fixPush"]["line"]["text"],
        "not pushed: pushed meanwhile"
    );
}
