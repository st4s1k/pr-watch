//! What a rebase says about the PR's patches, run against `prw` with real git on a temp remote: its one comment names
//! whether the changes moved, and a rebase that changed no patch keeps the private review (the head it read moves to
//! the new head, its findings follow main's changes), one that changed a patch leaves the review to a new pass.
use crate::common;

use common::ghworld::{answer, mine, open_prs_with};
use common::gitworld::{git, kept, remote, Remote, BRANCH};
use common::PRW;
use testkit::Sandbox;

const OFF: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
const FINDING: &str = "orders-167-f1";

/// `a.txt` with twelve lines, `l1` to `l12`, and `edit` applied to them (`(line, text)`: a line replaced).
fn lines(edit: Option<(usize, &str)>) -> String {
    (1..=12)
        .map(|n| match edit {
            Some((at, text)) if at == n => format!("{text}\n"),
            _ => format!("l{n}\n"),
        })
        .collect()
}

/// The PR's branch has changed line 8 of `a.txt` (a second commit over the first); the remote's head is the new one.
fn pr_touches_line_8(s: &Sandbox, remote: &mut Remote) {
    git(s, &remote.teammate, &["checkout", "-q", "main"]);
    std::fs::write(remote.teammate.join("a.txt"), lines(None)).unwrap();
    git(
        s,
        &remote.teammate,
        &["commit", "-q", "-am", "twelve lines"],
    );
    git(s, &remote.teammate, &["push", "-q", "origin", "main"]);
    git(s, &remote.teammate, &["checkout", "-q", BRANCH]);
    git(s, &remote.teammate, &["rebase", "-q", "main"]);
    std::fs::write(
        remote.teammate.join("a.txt"),
        lines(Some((8, "l8 by the PR"))),
    )
    .unwrap();
    git(
        s,
        &remote.teammate,
        &["commit", "-q", "-am", "ORD-5 touch line 8"],
    );
    git(s, &remote.teammate, &["push", "-q", "-f", "origin", BRANCH]);
    remote.head = remote.branch_head(s);
}

/// Main changes `a.txt` (the lines as `edit` makes them, `top` first when given): the PR is behind. The private review
/// read the PR's head with a finding at `a.txt:8`; the check has seen the PR behind, the rebase is yet to run.
fn behind_with_a_review(edit: Option<(usize, &str)>, top: Option<&str>) -> (Sandbox, Remote) {
    let s = Sandbox::new(PRW);
    s.config(OFF);
    let mut remote = remote(&s);
    pr_touches_line_8(&s, &mut remote);
    let moved = format!(
        "{}{}",
        top.map_or(String::new(), |top| format!("{top}\n")),
        lines(edit)
    );
    remote.main_moves(&s, "a.txt", &moved);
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
    assert_eq!(kept(&s, "orders#167")["state"], "behind_main");
    // the private review read this head and found something at line 8
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    let note = |name: &str, value: &str| {
        db.execute(
            "INSERT INTO serve (name, value) VALUES (?1, ?2)",
            [name, value],
        )
        .unwrap();
    };
    note("note:privreviewed:orders#167", &remote.head);
    note(
        &format!("note:finding:orders#167/{FINDING}"),
        r#"{"file": "a.txt", "line": 8, "title": "t", "problem": "p", "severity": "minor"}"#,
    );
    db.execute(
        "INSERT INTO items (pr, item, kind) VALUES ('orders#167', ?1, 'finding')",
        [FINDING],
    )
    .unwrap();
    s.config(ON);
    (s, remote)
}

fn note(s: &Sandbox, name: &str) -> Option<String> {
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    db.query_row("SELECT value FROM serve WHERE name = ?1", [name], |row| {
        row.get(0)
    })
    .ok()
}

fn comment(s: &Sandbox) -> String {
    let comments: Vec<String> = s
        .gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("issues/167/comments"))
        .collect();
    assert_eq!(comments.len(), 1, "{comments:?}");
    comments[0].clone()
}

#[test]
fn a_rebase_that_changed_no_patch_says_so_and_keeps_the_private_review() {
    // main puts a line on top: the PR's lines move down by one, its patches stay the same
    let (s, remote) = behind_with_a_review(None, Some("top"));
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let new = remote.branch_head(&s);
    assert_ne!(new, remote.head, "the rebase ran");
    assert!(
        comment(&s).contains("The changes are the same; only the base moved."),
        "{}",
        comment(&s)
    );
    // the review moved to the new head: no pass is queued for it, and its finding followed main's change
    assert_eq!(
        note(&s, "note:privreviewed:orders#167").as_deref(),
        Some(new.as_str())
    );
    let found: serde_json::Value =
        serde_json::from_str(&note(&s, &format!("note:finding:orders#167/{FINDING}")).unwrap())
            .unwrap();
    assert_eq!(found["line"], 9, "{found}");
    let cards = s.prw(&["cards", "--json"]).json();
    assert_eq!(cards["cards"][0]["rebase"]["patches"], true);
    // the card says the review was carried over from the old head
    let carried = &cards["cards"][0]["review"]["carried"];
    assert_eq!(carried["from"], remote.head[..7], "{carried}");
    assert_eq!(carried["base"], "main", "{carried}");
    // GitHub shows the new head; its review is the private one that moved, so the PR does not wait for a pass
    open_prs_with(&s, &[mine(167, (&new, BRANCH, "main"), "clean")], vec![]);
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_ne!(
        kept(&s, "orders#167")["state"],
        "in_review",
        "{} {}",
        kept(&s, "orders#167"),
        s.prw(&["cards", "--json"]).out
    );
    assert_eq!(
        note(&s, "note:privreviewed:orders#167").as_deref(),
        Some(new.as_str())
    );
}

#[test]
fn a_rebase_that_changed_a_patch_names_its_file_and_leaves_the_review_to_a_new_pass() {
    // main changes line 6, two above the PR's line 8: the rebase is clean, but the PR's hunk now has other context
    let (s, remote) = behind_with_a_review(Some((6, "l6 by main")), None);
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_ne!(remote.branch_head(&s), remote.head, "the rebase ran");
    let said = comment(&s);
    assert!(
        said.contains("The rebase changed the patches in `a.txt`: worth a second look."),
        "{said}"
    );
    assert_eq!(
        note(&s, "note:privreviewed:orders#167").as_deref(),
        Some(remote.head.as_str())
    );
    assert_eq!(kept(&s, "orders#167")["state"], "in_review");
}
