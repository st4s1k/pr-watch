use prw_types::clock;

use super::*;

fn rules(hours: Option<(u32, u32)>) -> Rules {
    Rules {
        on: true,
        background: true,
        max_lines: None,
        max_per_day: None,
        max_wait: 900,
        quiet: 300,
        hours,
    }
}

const DAYTIME: Option<(u32, u32)> = Some((8 * 60, 19 * 60));

fn at(text: &str) -> i64 {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    clock::parse(text).unwrap()
}

fn evening_before() -> Vec<(String, Entry)> {
    [
        ("big", 2000, "2026-11-02T19:05:00Z"),
        ("small", 5, "2026-11-02T19:30:00Z"),
    ]
    .map(|(name, lines, since)| {
        let entry = Entry {
            at: at(since),
            lines,
            ..Entry::default()
        };
        (name.to_string(), entry)
    })
    .into()
}

#[test]
fn prs_of_the_evening_before_go_smallest_first_when_the_hours_start() {
    let morning = at("2026-11-03T08:01:00Z");
    let order = Entry::in_order(evening_before(), &rules(DAYTIME), morning);
    assert_eq!(order, ["small", "big"]);
}

#[test]
fn prs_of_the_evening_before_go_oldest_first_once_they_waited_inside_the_hours() {
    let quarter_past = at("2026-11-03T08:15:00Z");
    let order = Entry::in_order(evening_before(), &rules(DAYTIME), quarter_past);
    assert_eq!(order, ["big", "small"]);
}

#[test]
fn the_wait_for_the_author_is_no_wait_for_a_worker() {
    let entry = Entry {
        at: at("2026-11-02T10:00:00Z"),
        ..pushed(at("2026-11-02T10:05:00Z"))
    };
    let quiet_ended = at("2026-11-02T10:10:00Z");
    assert_eq!(entry.quiet_until(300), Some(quiet_ended));
    let since = |now| entry.goes_ahead_since(&rules(None), at(now));
    assert_eq!(since("2026-11-02T10:20:00Z"), None);
    assert_eq!(since("2026-11-02T10:25:00Z"), Some(quiet_ended));
}

#[test]
fn with_no_hours_the_wait_counts_from_the_first_time_in_line_and_never_with_the_setting_off() {
    let entry = Entry {
        at: 1000,
        ..Entry::default()
    };
    assert_eq!(entry.goes_ahead_since(&rules(None), 1899), None);
    assert_eq!(entry.goes_ahead_since(&rules(None), 1900), Some(1000));
    let off = Rules {
        max_wait: 0,
        ..rules(None)
    };
    assert_eq!(entry.goes_ahead_since(&off, 100_000), None);
}

#[test]
fn outside_the_hours_no_pr_has_waited_long() {
    let entry = Entry {
        at: at("2026-11-02T18:00:00Z"),
        ..Entry::default()
    };
    let since = |now| entry.goes_ahead_since(&rules(DAYTIME), at(now));
    assert_eq!(since("2026-11-02T18:59:00Z"), Some(entry.at));
    assert_eq!(since("2026-11-02T19:00:00Z"), None);
    assert_eq!(since("2026-11-03T07:59:00Z"), None);
}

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
    let order = Entry::in_order(entries, &rules(None), 100);
    assert_eq!(
        order,
        ["pr500falseSome(1)", "pr900falseNone", "pr1trueNone"]
    );
    let late = Entry::in_order(
        vec![at(1, true, None), at(900, false, None)],
        &rules(None),
        100_000,
    );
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
        Entry::in_order(yours, &rules(None), 100),
        ["api#315", "api#99", "web#7"]
    );
    let theirs = vec![
        at("api#315", false),
        at("api#99", false),
        at("web#7", false),
    ];
    assert_eq!(
        Entry::in_order(theirs, &rules(None), 100),
        ["api#99", "api#315", "web#7"]
    );
}

#[test]
fn a_check_that_reads_the_pr_tells_the_entry_its_head_and_whose_it_is() {
    let mut entry = Entry::default();
    let own = picture(true, "aaaa000");
    entry.look(&own, 20);
    assert_eq!((entry.head.as_str(), entry.mine), (own.head_str(), true));
}
