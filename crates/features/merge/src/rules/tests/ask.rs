use prw_pr::picture::Thread;
use prw_types::CommitSha;

use super::*;

fn sha(s: &str) -> CommitSha {
    s.parse().unwrap()
}

#[test]
fn decide_first_is_idempotent_and_marks_seen_when_person_reviewed() {
    let seen = ReadAt::of(
        Some(sha("a000167")),
        1,
        AskFirstSnap {
            key: "o#1".into(),
            already_asked: false,
            has_session: true,
            group_started: false,
            existing: ExistingReview {
                requested: false,
                by_person: true,
            },
            group: None,
            now: 20_000 * 86_400,
        },
    )
    .unwrap();
    assert!(matches!(
        AskRule::decide_first(&seen),
        FirstOutcome::MarkSeen(_)
    ));

    let again = ReadAt::of(
        Some(sha("a000167")),
        1,
        AskFirstSnap {
            already_asked: true,
            ..seen.value
        },
    )
    .unwrap();
    assert_eq!(AskRule::decide_first(&again), FirstOutcome::Nothing);
}

#[test]
fn reviewers_from_and_in_turn_exclude_bots_self_author_and_rotate() {
    let me: GitLogin = "me".parse().unwrap();
    let names = AskRule::reviewers_from(
        &[MergedReview {
            author: "carl".parse().ok(),
            reviewers: ["bob", "ann", "ci[bot]", "me", "carl"]
                .map(|s| s.parse().unwrap())
                .to_vec(),
        }],
        Some(&me),
    );
    assert_eq!(names, vec!["ann", "bob"]);
    assert_eq!(AskRule::in_turn(names, "ann"), vec!["bob", "ann"]);
    assert_eq!(AskRule::since_date(20_000 * 86_400), "2024-09-04");
}

#[test]
fn decide_again_ignores_unanswered_threads_unless_dismissed_and_skips_kept() {
    let me: GitLogin = "me".parse().unwrap();
    let review = |by: &str, state: &str, head: &str| Review {
        by: by.into(),
        state: state.into(),
        head: head.parse().ok(),
        ..Review::default()
    };
    let pic = Picture {
        head: Some(sha("bbbb002")),
        reviews: vec![
            review("ann", "APPROVED", "0000111"),
            review("bob", "COMMENTED", "0000111"),
            review("cat", "COMMENTED", "0000111"),
            review("dan", "CHANGES_REQUESTED", "aaaa001"),
            review("me", "COMMENTED", "0000111"),
        ],
        threads: vec![
            Thread {
                by: "bob".into(),
                answered: false,
                ..Thread::default()
            },
            Thread {
                by: "cat".into(),
                answered: true,
                ..Thread::default()
            },
        ],
        ..Picture::default()
    };
    let read = ReadAt::of(Some(sha("bbbb002")), 1, &pic).unwrap();
    let PendingAsk { due, .. } = AskRule::decide_again(&read, Some(&me), None, "");
    assert_eq!(due, vec!["ann", "cat", "dan"]);

    let PendingAsk {
        due: after_rebase, ..
    } = AskRule::decide_again(&read, Some(&me), None, "aaaa001");
    assert_eq!(after_rebase, vec!["ann", "bob", "cat"]);

    let PendingAsk { due: rerun, .. } =
        AskRule::decide_again(&read, Some(&me), Some("bbbb002|ann,bob,cat"), "aaaa001");
    assert_eq!(rerun, Vec::<String>::new());
}
