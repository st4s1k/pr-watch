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
            already_asked: false,
            has_session: true,
            started: None,
            on_github: OnGitHub {
                reviewed: vec!["ann".into()],
                ..OnGitHub::default()
            },
            group: None,
            now: 20_000 * 86_400,
        },
    )
    .unwrap();
    assert_eq!(AskRule::decide_first(&seen, None), FirstOutcome::MarkSeen);

    let again = ReadAt::of(
        Some(sha("a000167")),
        1,
        AskFirstSnap {
            already_asked: true,
            ..seen.value
        },
    )
    .unwrap();
    assert_eq!(AskRule::decide_first(&again, None), FirstOutcome::Nothing);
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

#[test]
fn a_person_review_counts_and_a_bot_or_my_own_does_not() {
    let me: GitLogin = "me".parse().unwrap();
    let review = |by: &str, mine: bool| Review {
        by: by.into(),
        state: "COMMENTED".into(),
        mine,
        ..Review::default()
    };
    let bots_and_mine = Picture {
        reviews: vec![review("ci[bot]", false), review("me", true)],
        ..Picture::default()
    };
    assert_eq!(
        OnGitHub::of(&bots_and_mine, Some(&me)).reviewed,
        Vec::<String>::new()
    );

    let with_a_person = Picture {
        reviews: vec![review("ci[bot]", false), review("ann", false)],
        ..Picture::default()
    };
    assert_eq!(OnGitHub::of(&with_a_person, Some(&me)).reviewed, ["ann"]);
}

#[test]
fn a_group_asks_each_person_once_whatever_the_case_of_their_name() {
    let me: GitLogin = "me".parse().unwrap();
    let logins: Vec<String> = ["Ann", "bob", "cat", "me", "ci[bot]"]
        .map(String::from)
        .to_vec();

    let nobody = OnGitHub::default();

    let first = AskRule::group_pending(Vec::new(), &nobody, &logins, Some(&me));
    assert_eq!(
        first,
        PendingAsk {
            asked: Vec::new(),
            due: vec!["Ann".into(), "bob".into(), "cat".into()],
        }
    );

    let kept = vec!["ann".into(), "bob".into()];
    let later = AskRule::group_pending(kept, &nobody, &logins, Some(&me));
    assert_eq!(
        later,
        PendingAsk {
            asked: vec!["ann".into(), "bob".into()],
            due: vec!["cat".into()],
        }
    );

    for on_github in [
        OnGitHub {
            requested: vec!["ANN".into(), "BOB".into(), "dan".into()],
            ..OnGitHub::default()
        },
        OnGitHub {
            reviewed: vec!["BOB".into()],
            ..OnGitHub::default()
        },
        OnGitHub {
            taken_off: vec!["BOB".into()],
            ..OnGitHub::default()
        },
    ] {
        let known = AskRule::group_pending(vec!["ann".into()], &on_github, &logins, Some(&me));
        assert_eq!(
            known,
            PendingAsk {
                asked: vec!["ann".into(), "bob".into()],
                due: vec!["cat".into()],
            },
            "{on_github:?}"
        );
    }
}

#[test]
fn a_review_with_no_head_read_is_never_counted_as_lost() {
    let me: GitLogin = "me".parse().unwrap();
    let pic = Picture {
        head: Some(sha("bbbb002")),
        reviews: vec![
            Review {
                by: "ann".into(),
                state: "APPROVED".into(),
                head: None,
                ..Review::default()
            },
            Review {
                by: "bob".into(),
                state: "APPROVED".into(),
                head: Some(sha("0000111")),
                ..Review::default()
            },
        ],
        ..Picture::default()
    };
    let read = ReadAt::of(Some(sha("bbbb002")), 1, &pic).unwrap();
    assert_eq!(AskRule::lost(&read, Some(&me), ""), vec!["bob"]);
}
