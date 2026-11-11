//! The act of a GitHub post with no push: a fix that is no commit (the files are outside the repo, or only the
//! description). `prw` run as a program with real git and the fake gh logging every call: the session says its fixes
//! are staged, nothing is staged, the replies it wrote go up once in their threads, the finding it fixed is done, and
//! the branch on GitHub stays where it was.
use crate::common;

use common::ghworld::{answer, thread_quiet};
use common::gitworld::{kept, picture, remote, send};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn posts(s: &Sandbox) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("addPullRequestReviewThreadReply"))
        .collect()
}

fn item_state(s: &Sandbox, id: &str) -> String {
    let list = s.prw(&["state", "items", "orders#167", "--json"]).json();
    list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["item"] == id)
        .map_or(String::new(), |item| item["state"].as_str().unwrap().into())
}

/// The sandbox with PR 167 in Fixing and its worktree with nothing staged.
fn base() -> (Sandbox, common::gitworld::Remote) {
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
    assert_eq!(s.prw(&["checkout", "orders", "167"]).code, 0);
    (s, remote)
}

/// The base, a finding f1 that the session answers with a diff of a file on this Mac (not of the repo), and a draft
/// reply to Ann's comment.
fn world() -> (Sandbox, common::gitworld::Remote) {
    let (s, remote) = base();
    let job = kept(&s, "orders#167")["job"].as_str().unwrap().to_string();
    let found = [
        "state",
        "item",
        "orders#167",
        "f1",
        "found",
        "--by",
        "app",
        "--job",
        &job,
        "--kind",
        "finding",
    ];
    assert_eq!(s.prw(&found).code, 0);
    assert_eq!(s.prw(&["ack", "orders", "167", "f1"]).code, 0);
    let doc = s.home().join("notes.md");
    std::fs::write(&doc, "the plan\n").unwrap();
    let diff = s.home().join("notes.diff");
    let path = doc.to_str().unwrap().trim_start_matches('/');
    std::fs::write(
        &diff,
        format!(
            "diff --git a/{path} b/{path}\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1 @@\n+the plan\n"
        ),
    )
    .unwrap();
    let said = s.prw(&[
        "settled",
        "orders",
        "167",
        "f1",
        "fixed",
        "Fixed: written down.",
        "--diff",
        diff.to_str().unwrap(),
    ]);
    assert_eq!(said.code, 0, "{}", said.err);
    let draft = s.prw(&["reply", "orders", "167", "t-1", "Done in the notes."]);
    assert_eq!(draft.code, 0, "{}", draft.err);
    (s, remote)
}

#[test]
fn a_fix_outside_the_repo_with_nothing_staged_keeps_posting_its_replies_once() {
    let (s, remote) = world();
    assert!(
        posts(&s).is_empty(),
        "nothing is posted before the session says so"
    );

    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "no_push");

    let posted = posts(&s);
    assert_eq!(posted.len(), 1, "{posted:?}");
    assert!(
        posted[0].contains("t-1") && posted[0].contains("Done in the notes."),
        "{posted:?}"
    );
    assert_eq!(
        item_state(&s, "f1"),
        "done",
        "the finding fixed outside the repo is done"
    );
    assert_eq!(remote.branch_head(&s), remote.head, "no push");
    assert_eq!(remote.over_main(&s).0, 1);

    // a later check posts nothing again
    let again = s.prw(&["check", "--once"]);
    assert_eq!(again.code, 0, "{}", again.err);
    assert_eq!(posts(&s).len(), 1);
}

#[test]
fn a_fix_in_the_repo_with_nothing_staged_is_still_refused() {
    let (s, _) = world();
    let folder = s.prw(&["checkout", "orders", "167"]).out.trim().to_string();
    let job = kept(&s, "orders#167")["job"].as_str().unwrap().to_string();
    let found = [
        "state",
        "item",
        "orders#167",
        "f2",
        "found",
        "--by",
        "app",
        "--job",
        &job,
        "--kind",
        "finding",
    ];
    assert_eq!(s.prw(&found).code, 0);
    assert_eq!(s.prw(&["ack", "orders", "167", "f2"]).code, 0);
    std::fs::write(std::path::Path::new(&folder).join("a.txt"), "x\n").unwrap();
    let diff = s.home().join("repo.diff");
    std::fs::write(
        &diff,
        "diff --git a/a.txt b/a.txt\n--- /dev/null\n+++ b/a.txt\n@@ -0,0 +1 @@\n+x\n",
    )
    .unwrap();
    let said = s.prw(&[
        "settled",
        "orders",
        "167",
        "f2",
        "fixed",
        "Fixed.",
        "--diff",
        diff.to_str().unwrap(),
    ]);
    assert_eq!(said.code, 0, "{}", said.err);
    let run = s.prw(&["fixes-staged", "orders", "167"]);
    assert_ne!(run.code, 0, "a fix of the repo's files needs a commit");
    assert!(run.err.contains("nothing is staged"), "{}", run.err);
    assert!(posts(&s).is_empty());
    assert_eq!(item_state(&s, "f1"), "fixed_locally", "nothing was settled");
}

#[test]
fn a_reply_that_speaks_of_a_change_with_nothing_staged_in_the_worktree_is_refused() {
    let (s, remote) = base();
    let own = s.home().join("own");
    std::fs::create_dir_all(&own).unwrap();
    let git = |args: &[&str]| {
        let run = std::process::Command::new("git")
            .arg("-C")
            .arg(&own)
            .args(args)
            .output()
            .unwrap();
        assert!(run.status.success(), "{args:?}");
    };
    git(&["init", "-q"]);
    std::fs::write(own.join("t.txt"), "x\n").unwrap();
    git(&["add", "t.txt"]);
    let said = s.prw(&["reply", "orders", "167", "t-1", "Fair point, added."]);
    assert_eq!(said.code, 0, "{}", said.err);

    let run = s.prw(&["fixes-staged", "orders", "167"]);
    assert_ne!(run.code, 0, "{}", run.out);
    assert!(run.err.contains("speaks of a change"), "{}", run.err);
    assert!(run.err.contains("checkouts"), "{}", run.err);
    assert!(posts(&s).is_empty());
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert!(posts(&s).is_empty(), "the reply is not due");
    assert_eq!(remote.branch_head(&s), remote.head);
}

#[test]
fn a_not_changed_reply_with_nothing_staged_is_posted_and_pushes_nothing() {
    let (s, remote) = base();
    let said = s.prw(&[
        "settled",
        "orders",
        "167",
        "t-1",
        "no-change",
        "the test needs it",
        "--reply",
        "Left as it is.",
    ]);
    assert_eq!(said.code, 0, "{}", said.err);
    let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "no_push");
    assert_eq!(posts(&s).len(), 1);
    assert_eq!(remote.branch_head(&s), remote.head);
}
