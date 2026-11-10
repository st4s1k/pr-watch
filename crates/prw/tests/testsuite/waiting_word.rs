//! `prw waiting <repo> <pr>` lists what a PR still has to post or push, one line each, and writes nothing; `prw
//! post-replies` says why it posted nothing. `prw` runs as a program with real git and the fake gh.
use crate::common;

use common::ghworld::{answer, thread_quiet};
use common::gitworld::{picture, remote, send, stage};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const AT: [(&str, &str); 2] = [
    ("PRW_NOW", "2026-11-09T15:08:00Z"),
    ("PRW_ZONE_OFFSET_MINUTES", "0"),
];

fn world(s: &Sandbox, reads: bool) {
    let mut answers = vec![answer(
        &["api", "graphql"],
        &["addPullRequestReviewThreadReply"],
        "{}".into(),
    )];
    if reads {
        answers.insert(0, thread_quiet());
    }
    s.world(&json!({ "answers": answers }).to_string());
}

fn start(s: &Sandbox, reads: bool) {
    s.config(CONFIG);
    world(s, reads);
    let remote = remote(s);
    send(s, vec![picture(&remote.head, json!({}))]);
}

fn waiting(s: &Sandbox) -> String {
    let run = s.prw_with(&AT, "", &["waiting", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    run.out
}

fn reply(s: &Sandbox, thread: &str) {
    let run = s.prw(&["reply", "orders", "167", thread, "Fixed: renamed it."]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn push(s: &Sandbox, extra: &[&str]) {
    stage(s, "fix.txt", "the fix\n");
    let mut words = vec!["fixes-staged", "orders", "167", "--json"];
    words.extend(extra);
    let run = s.prw_with(&AT, "", &words);
    assert_eq!(run.code, 0, "{}", run.err);
}

#[test]
fn a_posted_reply_says_posted_with_its_time() {
    let s = Sandbox::new(PRW);
    start(&s, true);
    reply(&s, "t-1");
    push(&s, &[]);

    assert_eq!(waiting(&s).trim(), "reply in t-1: posted 15:08");
}

#[test]
fn a_written_reply_waits_for_a_push() {
    let s = Sandbox::new(PRW);
    start(&s, false);
    let off = s.prw(&["switch", "orders#167", "auto_push", "off"]);
    assert_eq!(off.code, 0, "{}", off.err);
    reply(&s, "t-1");
    push(&s, &[]);
    assert_eq!(
        waiting(&s).lines().collect::<Vec<_>>(),
        [
            "reply in t-1: written, posts with the next push",
            "push: staged, pushes when the lease is clear"
        ]
    );
}

#[test]
fn a_reply_the_push_made_due_but_github_did_not_take_posts_at_the_next_check() {
    let s = Sandbox::new(PRW);
    start(&s, false);
    reply(&s, "t-1");
    push(&s, &[]);

    assert_eq!(
        waiting(&s).trim(),
        "reply in t-1: due, posts at the next check"
    );
}

#[test]
fn a_staged_push_and_a_kept_note_are_both_listed() {
    let s = Sandbox::new(PRW);
    start(&s, true);
    let off = s.prw(&["switch", "orders#167", "auto_push", "off"]);
    assert_eq!(off.code, 0, "{}", off.err);
    let note = s.home().join("note.md");
    std::fs::write(&note, "1. Renamed it.\n").unwrap();
    push(&s, &["--note", &note.to_string_lossy()]);

    assert_eq!(
        waiting(&s).lines().collect::<Vec<_>>(),
        [
            "push: staged, pushes when the lease is clear",
            "push note: kept, posts with the next push"
        ]
    );
}

#[test]
fn a_pr_with_nothing_says_nothing_waits() {
    let s = Sandbox::new(PRW);
    start(&s, true);

    assert_eq!(waiting(&s).trim(), "nothing waits");
}

#[test]
fn the_word_changes_no_row() {
    let s = Sandbox::new(PRW);
    start(&s, false);
    let off = s.prw(&["switch", "orders#167", "auto_push", "off"]);
    assert_eq!(off.code, 0, "{}", off.err);
    reply(&s, "t-1");
    push(&s, &[]);
    let rows = || {
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        ["replies", "staged", "serve"]
            .map(|table| {
                let mut query = db.prepare(&format!("SELECT * FROM {table}")).unwrap();
                let width = query.column_count();
                query
                    .query_map([], |row| {
                        Ok((0..width)
                            .map(|at| format!("{:?}", row.get_ref(at).unwrap()))
                            .collect::<Vec<_>>())
                    })
                    .unwrap()
                    .map(Result::unwrap)
                    .collect::<Vec<_>>()
            })
            .to_vec()
    };
    let before = rows();
    let first = waiting(&s);
    assert_eq!(waiting(&s), first);
    assert_eq!(rows(), before);
}

#[test]
fn post_replies_says_a_reply_is_posted_already_and_not_zero_of_zero() {
    let s = Sandbox::new(PRW);
    start(&s, true);
    reply(&s, "t-1");
    push(&s, &[]);

    let run = s.prw_with(&AT, "", &["post-replies", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        run.out.trim(),
        "orders#167: 1 reply was posted at 15:08, none is due"
    );
}

#[test]
fn the_fix_build_review_and_chat_sessions_may_run_it_and_the_others_may_not() {
    let s = Sandbox::new(PRW);
    for (kind, allowed) in [
        ("fix", true),
        ("build", true),
        ("review", true),
        ("chat", true),
        ("plan", false),
        ("check", false),
    ] {
        let words = s.prw(&["guard", "words", kind]);
        assert_eq!(words.code, 0, "{}", words.err);
        let listed = words
            .out
            .lines()
            .any(|line| line.starts_with("- `prw waiting`"));
        assert_eq!(listed, allowed, "{kind}: {}", words.out);
    }
}
