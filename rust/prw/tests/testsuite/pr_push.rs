//! What prw does to a PR, part 1 end to end: the git adapter and Pushing. `prw` runs as a program in the testkit's
//! sandbox with real git on a temp bare remote and the fake gh. One scenario: the PR's worktree, Auto-push off keeps
//! the fixes staged, on pushes them at the next check, a word that has no fix job is refused, and a merged PR's
//! worktree is gone at the next check.
use crate::common;

use common::ghworld::{answer, node, thread_quiet, world_for};
use common::gitworld::{git, kept, picture, remote, send, stage, Remote, BRANCH, TITLE};
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

/// GitHub's world: PR 167 as `extra` changes it, and the thread reply's answer.
fn github(s: &Sandbox, remote: &Remote, extra: Value) {
    let mut fields = json!({"headRefOid": remote.head, "headRefName": BRANCH});
    for (name, value) in extra.as_object().expect("extra") {
        fields[name] = value.clone();
    }
    let pr = node(167, "me", TITLE, fields);
    s.world(
        &json!({"answers": [
            thread_quiet(),
            answer(&["api", "graphql"], &["addPullRequestReviewThreadReply"], "{}".into()),
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, pr)]).to_string()),
        ]})
        .to_string(),
    );
}

fn checkout_dir(s: &Sandbox) -> std::path::PathBuf {
    s.state().join("checkouts").join("orders-167")
}

fn posted(s: &Sandbox) -> usize {
    s.gh_calls()
        .iter()
        .filter(|call| call.join(" ").contains("addPullRequestReviewThreadReply"))
        .count()
}

#[test]
fn what_prw_does_to_a_pr_part_one() {
    let s = Sandbox::new(PRW);
    common::auto_on(&s, "orders#167");
    s.config(CONFIG);
    let remote = remote(&s);
    github(&s, &remote, json!({}));

    // a PR prw knows nothing of has no worktree and no fix to stage
    let none = s.prw(&["checkout", "orders", "167"]);
    assert_eq!(
        (none.code, none.err.lines().count()),
        (1, 1),
        "{}",
        none.err
    );
    assert_eq!(s.prw(&["fixes-staged", "orders", "167"]).code, 1);

    // a word of the fix job with no fix job running is refused with one line, and nothing is staged
    send(
        &s,
        vec![picture(
            &remote.head,
            json!({"findings": 0, "teammate_comments": 0}),
        )],
    );
    let idle = s.prw(&["fixes-staged", "orders", "167"]);
    assert_eq!(
        (idle.code, idle.err.lines().count()),
        (1, 1),
        "{}",
        idle.err
    );
    assert!(idle.err.contains("fix"), "{}", idle.err);

    // the PR gets findings: Fixing. Its worktree is the one place the fix is made, at the head that was read.
    send(&s, vec![picture(&remote.head, json!({}))]);
    assert_eq!(kept(&s, "orders#167")["state"], "fixing");
    let run = s.prw(&["checkout", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.out.trim(), checkout_dir(&s).to_str().unwrap());
    assert_eq!(
        git(&s, &checkout_dir(&s), &["rev-parse", "HEAD"]),
        remote.head
    );

    // Auto-push off for this PR: the fixes stay staged and say so, nothing is pushed
    let off = s.prw(&["switch", "orders#167", "auto_push", "off"]);
    assert_eq!(off.code, 0, "{}", off.err);
    let reply = s.prw(&["reply", "orders", "167", "t-1", "Fixed: renamed it."]);
    assert_eq!(reply.code, 0, "{}", reply.err);
    stage(&s, "fix.txt", "the fix\n");
    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "staged");
    assert_eq!(kept(&s, "orders#167")["state"], "staged");
    assert_eq!(remote.branch_head(&s), remote.head);
    let cards = s.prw(&["cards", "--json"]).json();
    let card = &cards["cards"][0];
    assert_eq!(card["key"], "orders#167");
    assert_eq!(
        card["fixPush"]["says"],
        "Fixes staged, waiting for you: Auto-push is off"
    );
    assert_eq!(
        card["fixPush"]["line"],
        json!({"text": "Fixes staged, waiting for you: Auto-push is off", "needs": true}),
        "the Push step's line says why nothing is pushed"
    );
    let text = s.prw(&["fixes-staged", "orders", "167"]);
    assert_eq!(
        text.code, 1,
        "a second word with nothing running is refused"
    );
    // a check with Auto-push off pushes nothing either
    github(&s, &remote, json!({}));
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(kept(&s, "orders#167")["state"], "staged");
    assert_eq!(remote.branch_head(&s), remote.head);
    assert_eq!(posted(&s), 0);

    // switched on, the next check pushes the staged fix in the PR's one commit, then posts the reply
    let on = s.prw(&["switch", "orders#167", "auto_push", "on"]);
    assert_eq!(on.code, 0, "{}", on.err);
    let check = s.prw(&["check", "--once"]);
    assert_eq!(check.code, 0, "{}", check.err);
    assert_eq!(remote.over_main(&s), (1, TITLE.to_string()));
    assert_eq!(remote.file(&s, "fix.txt"), "the fix");
    assert_eq!(kept(&s, "orders#167")["state"], "in_review");
    assert_eq!(posted(&s), 1);

    // the push is the Push step's line once GitHub shows the new head: its sha, the items it fixed and nothing held
    let pushed = remote.branch_head(&s);
    github(&s, &remote, json!({"headRefOid": pushed}));
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    let line = s.prw(&["cards", "--json"]).json()["cards"][0]["fixPush"]["line"].clone();
    assert_eq!(line["sha"], pushed.as_str(), "{line}");
    assert_eq!(line["text"], format!("pushed {}", &pushed[..7]));
    assert_eq!(line["needs"], false);
    assert!(
        line["ids"].is_array() && line["others"].is_array(),
        "{line}"
    );

    // merged: the worktree is gone at the next check
    assert!(checkout_dir(&s).exists());
    github(&s, &remote, json!({"merged": true}));
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(kept(&s, "orders#167")["state"], "merged");
    assert!(
        !checkout_dir(&s).exists(),
        "the merged PR's worktree is removed"
    );
}

#[test]
fn a_merged_prs_leftover_stashes_are_dropped_with_its_worktree_and_no_others() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let remote = remote(&s);
    github(&s, &remote, json!({}));
    send(&s, vec![picture(&remote.head, json!({}))]);
    assert_eq!(s.prw(&["checkout", "orders", "167"]).code, 0);
    let clone = s.state().join("checkouts").join(".repos").join("orders");
    // what Throw away saves, of this PR, of PR 16 (its number starts the same) and one of the maintainer's own
    let stash = |name: &str, message: &str| {
        let folder = checkout_dir(&s);
        std::fs::write(folder.join(name), "left\n").unwrap();
        git(
            &s,
            &folder,
            &["stash", "push", "--include-untracked", "-m", message],
        );
    };
    stash(
        "one.txt",
        "pr-watch: orders#16 leftovers 2026-11-06T09:00:00Z",
    );
    stash(
        "two.txt",
        "pr-watch: orders#167 leftovers 2026-11-06T10:00:00Z",
    );
    stash("three.txt", "my own idea");
    stash(
        "four.txt",
        "pr-watch: orders#167 leftovers 2026-11-06T11:00:00Z",
    );

    github(&s, &remote, json!({"merged": true}));
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert!(!checkout_dir(&s).exists(), "the worktree is removed");
    let left = git(&s, &clone, &["stash", "list"]);
    assert_eq!(left.lines().count(), 2, "{left}");
    assert!(left.contains("orders#16 leftovers"), "{left}");
    assert!(left.contains("my own idea"), "{left}");
    assert!(!left.contains("orders#167"), "{left}");
}
