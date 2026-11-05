//! The act of the push note, a GitHub comment: `prw fixes-staged --note <file>` keeps the session's note with the
//! staged fixes, and the push that lands (Auto-push at once, your Push at the next check) posts it as one PR comment
//! whose first line is PR Watch's mark. No push, no comment; a lost lease keeps the note for the push that does land.
use crate::common;

use common::ghworld::{answer, mine, open_prs_with};
use common::gitworld::{kept, picture, remote, send, stage, Remote, BRANCH};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const NOTE: &str = "1. Renamed the helper.\n2. Ran `OrdersTest`, green.\n";

/// GitHub's world: PR 167 clean at `head`, and the comment's post accepted.
fn github(s: &Sandbox, head: &str) {
    let post = answer(
        &["api", "-X", "POST"],
        &["issues/167/comments"],
        "{}".into(),
    );
    open_prs_with(s, &[mine(167, (head, BRANCH, "main"), "clean")], vec![post]);
}

/// The sandbox with the remote, PR 167 fixing, a fix staged in its worktree and the note written to a file.
fn staged(s: &Sandbox) -> (Remote, String) {
    s.config(CONFIG);
    let remote = remote(s);
    github(s, &remote.head);
    send(s, vec![picture(&remote.head, json!({}))]);
    assert_eq!(kept(s, "orders#167")["state"], "fixing");
    stage(s, "fix.txt", "the fix\n");
    let file = s.home().join("note.md");
    std::fs::write(&file, NOTE).unwrap();
    (remote, file.to_string_lossy().into_owned())
}

/// The calls that post a comment in PR 167's conversation.
fn comments(s: &Sandbox) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("issues/167/comments"))
        .collect()
}

#[test]
fn a_push_that_lands_posts_the_note_once_with_the_mark_of_pr_watch_first() {
    let s = Sandbox::new(PRW);
    let (remote, note) = staged(&s);

    let run = s.prw(&["fixes-staged", "orders", "167", "--note", &note, "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "pushed");

    let posted = comments(&s);
    assert_eq!(posted.len(), 1, "{posted:?}");
    assert!(
        posted[0].contains(&format!("body=<!-- pr-watch:push-note -->\n{NOTE}")),
        "{posted:?}"
    );
    let pushed = remote.branch_head(&s);
    assert_ne!(pushed, remote.head);

    // the checks after it say nothing more
    github(&s, &pushed);
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(comments(&s).len(), 1);
}

#[test]
fn without_a_push_there_is_no_comment_and_the_push_you_allow_posts_it_at_the_next_check() {
    let s = Sandbox::new(PRW);
    let (remote, note) = staged(&s);
    let off = s.prw(&["switch", "orders#167", "auto_push", "off"]);
    assert_eq!(off.code, 0, "{}", off.err);

    let run = s.prw(&["fixes-staged", "orders", "167", "--note", &note, "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "staged");
    assert_eq!(comments(&s).len(), 0, "nothing was pushed, nothing is said");
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(
        comments(&s).len(),
        0,
        "a check with Auto-push off says nothing"
    );
    assert_eq!(remote.branch_head(&s), remote.head);

    // Auto-push on is the yes: the next check pushes and the note goes up with the push
    let on = s.prw(&["switch", "orders#167", "auto_push", "on"]);
    assert_eq!(on.code, 0, "{}", on.err);
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_ne!(remote.branch_head(&s), remote.head, "the check pushed");
    let posted = comments(&s);
    assert_eq!(posted.len(), 1, "{posted:?}");
    assert!(posted[0].contains(NOTE), "{posted:?}");
}

#[test]
fn a_lost_lease_posts_nothing_and_keeps_the_note_for_the_push_that_does_land() {
    let s = Sandbox::new(PRW);
    let (remote, note) = staged(&s);
    let theirs = remote.teammate_pushes(&s);

    let run = s.prw(&["fixes-staged", "orders", "167", "--note", &note, "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.json()["outcome"], "lease_lost");
    assert_eq!(comments(&s).len(), 0, "{:?}", comments(&s));

    // the review reads the teammate's head, a fix session stages again with no note of its own: the kept one goes up
    send(&s, vec![picture(&theirs, json!({}))]);
    let review = kept(&s, "orders#167")["job"].as_str().unwrap().to_string();
    let end = s.prw(&["state", "done", "orders#167", "findings", "--job", &review]);
    assert_eq!(end.code, 0, "{}", end.err);
    assert_eq!(kept(&s, "orders#167")["state"], "fixing");
    stage(&s, "second.txt", "again\n");
    let again = s.prw(&["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(again.code, 0, "{}", again.err);
    assert_eq!(again.json()["outcome"], "pushed");
    assert_eq!(remote.file(&s, "second.txt"), "again");
    let posted = comments(&s);
    assert_eq!(posted.len(), 1, "{posted:?}");
    assert!(posted[0].contains(NOTE), "{posted:?}");
}

#[test]
fn a_note_file_that_cannot_be_read_is_refused_and_nothing_is_pushed() {
    let s = Sandbox::new(PRW);
    let (remote, _) = staged(&s);
    let missing = s.home().join("no-such-note.md");

    let run = s.prw(&[
        "fixes-staged",
        "orders",
        "167",
        "--note",
        &missing.to_string_lossy(),
    ]);
    assert_eq!(run.code, 2, "{}", run.out);
    assert_eq!(run.err.lines().count(), 1, "{}", run.err);
    assert!(run.err.contains("note"), "{}", run.err);
    assert_eq!(remote.branch_head(&s), remote.head);
    assert_eq!(kept(&s, "orders#167")["state"], "fixing");
    assert_eq!(comments(&s).len(), 0);
}
