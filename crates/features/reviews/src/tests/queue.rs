use super::*;

#[test]
fn a_short_pass_starts_after_every_full_review_but_after_none_asked_for() {
    let at = |lines, short, asked| {
        (
            format!("pr{lines}{short}{asked:?}"),
            Entry {
                at: 100,
                lines,
                short,
                asked,
                ..Entry::default()
            },
        )
    };
    let entries = vec![
        at(1, true, None),
        at(900, false, None),
        at(500, false, Some(1)),
    ];
    let order = Entry::in_order(entries, 100, 900);
    assert_eq!(
        order,
        ["pr500falseSome(1)", "pr900falseNone", "pr1trueNone"]
    );
    let late = Entry::in_order(vec![at(1, true, None), at(900, false, None)], 100_000, 900);
    assert_eq!(late, ["pr900falseNone", "pr1trueNone"]);
}

fn pushed(event_at: i64) -> Entry {
    Entry {
        at: 1000,
        event_at,
        waiting: Waiting {
            pushes: true,
            unanswered: false,
        },
        ..Entry::default()
    }
}

#[test]
fn the_wait_is_the_quiet_time_after_the_last_event_and_at_most_three_times_it_after_the_first() {
    let quiet = 300;
    assert_eq!(pushed(1000).quiet_until(quiet), Some(1300));
    assert_eq!(
        pushed(1200).quiet_until(quiet),
        Some(1500),
        "a later push moves it"
    );
    assert_eq!(
        pushed(1800).quiet_until(quiet),
        Some(1900),
        "never past 3 × quiet from the first"
    );
    assert_eq!(pushed(1000).quiet_until(0), None, "0: no wait");
}

#[test]
fn a_pass_you_asked_for_a_retry_or_a_pr_with_nothing_to_wait_for_does_not_wait() {
    let asked = Entry {
        asked: Some(1),
        ..pushed(1000)
    };
    let retry = Entry {
        retry: true,
        ..pushed(1000)
    };
    let calm = Entry {
        waiting: Waiting {
            pushes: false,
            unanswered: false,
        },
        ..pushed(1000)
    };
    let threads = Entry {
        waiting: Waiting {
            pushes: false,
            unanswered: true,
        },
        ..pushed(1000)
    };
    assert_eq!(asked.quiet_until(300), None);
    assert_eq!(retry.quiet_until(300), None);
    assert_eq!(calm.quiet_until(300), None);
    assert_eq!(threads.quiet_until(300), Some(1300));
}

fn picture(mine: bool, private_head: &str) -> Picture {
    Picture {
        mine,
        head: "bbbb111".parse().ok(),
        private_head: private_head.parse().ok(),
        unanswered: 1,
        ..Picture::default()
    }
}

#[test]
fn a_push_to_a_reviewed_pr_of_yours_waits_for_the_pushes_to_stop_and_a_first_review_does_not() {
    assert!(Entry::seen(&picture(true, "aaaa000"), 5).waiting.pushes);
    assert!(
        !Entry::seen(&picture(true, ""), 5).waiting.pushes,
        "a first private review"
    );
    assert!(
        !Entry::seen(&picture(true, "bbbb111"), 5).waiting.pushes,
        "the same head"
    );
    let theirs = Entry::seen(&picture(false, "aaaa000"), 5);
    assert!(
        !theirs.waiting.pushes && theirs.waiting.unanswered,
        "another's PR waits for answers, not pushes"
    );
}

#[test]
fn a_new_head_or_a_new_word_of_others_moves_the_wait_on_and_yours_does_not() {
    let mut entry = Entry::seen(&picture(false, ""), 10);
    entry.look(&picture(false, ""), 20);
    assert_eq!(entry.event_at, 10, "nothing changed");
    let mut spoken = picture(false, "");
    spoken.said = vec![prw_pr::picture::Said {
        by: "eve".into(),
        at: "2026-11-02T10:00:00Z".into(),
        ..Default::default()
    }];
    entry.look(&spoken, 30);
    assert_eq!(entry.event_at, 30, "eve spoke");
    let mut own = Entry::seen(&picture(true, "aaaa000"), 10);
    own.look(&spoken_by_others(), 40);
    assert_eq!(own.event_at, 10, "a word on your own PR is no push");
}

fn spoken_by_others() -> Picture {
    let mut one = picture(true, "aaaa000");
    one.said = vec![prw_pr::picture::Said {
        by: "eve".into(),
        at: "2026-11-02T10:00:00Z".into(),
        ..Default::default()
    }];
    one
}

#[test]
fn passes_of_the_same_size_and_time_start_your_newest_pr_first_and_anothers_lowest_first() {
    let at = |key: &str, mine| {
        (
            key.to_string(),
            Entry {
                at: 100,
                lines: 24,
                mine,
                ..Entry::default()
            },
        )
    };
    let yours = vec![at("api#99", true), at("api#315", true), at("web#7", true)];
    assert_eq!(
        Entry::in_order(yours, 100, 900),
        ["api#315", "api#99", "web#7"]
    );
    let theirs = vec![
        at("api#315", false),
        at("api#99", false),
        at("web#7", false),
    ];
    assert_eq!(
        Entry::in_order(theirs, 100, 900),
        ["api#99", "api#315", "web#7"]
    );
}
