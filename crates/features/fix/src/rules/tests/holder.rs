use std::collections::HashMap;

use prw_sessions::unreached::Unreached;

use super::*;

#[test]
fn holder_hold_silent_remind_and_nudge_follow_timers_and_idempotency() {
    let set = HolderRule::decide_hold("o#1", true, None, 100, 200);
    assert_eq!(set.changes.len(), 1);
    let kept = HolderRule::decide_hold("o#1", true, Some(150), 100, 300);
    assert_eq!(kept.changes, Vec::new());
    let cleared = HolderRule::decide_hold("o#1", false, Some(150), 100, 300);
    assert!(matches!(cleared.changes.as_slice(), [Change::Clear { .. }]));

    let items = vec![
        TellItemSnap {
            id: "f1".into(),
            told_at: Some(100),
            answered: false,
            nudged: false,
        },
        TellItemSnap {
            id: "f2".into(),
            told_at: Some(100),
            answered: true,
            nudged: false,
        },
    ];
    assert!(!HolderRule::decide_silent(true, &items, None, 699));
    assert!(HolderRule::decide_silent(true, &items, None, 700));
    assert!(!HolderRule::decide_silent(false, &items, None, 700));

    let (remind, ids, text) =
        HolderRule::decide_remind("o#1", false, false, &items, 700, " Act").unwrap();
    assert_eq!(ids, vec!["f1"]);
    assert_eq!(remind.changes.len(), 1);
    assert!(text.contains("f1 waits for your answer"), "{text}");

    let nudge = NudgeSnap {
        key: "o#1".into(),
        for_person: false,
        stopped: false,
        items: vec![NudgeItem {
            id: "c1".into(),
            told_at: 0,
        }],
        now: 3600,
        after: 600,
    };
    let (nudged, ntext) = HolderRule::decide_nudge(&nudge, " Answer").unwrap();
    assert_eq!(nudged.changes.len(), 1);
    assert!(ntext.contains("card turns red"), "{ntext}");

    let mut existing = HashMap::new();
    existing.insert("o#1".into(), "old".into());
    existing.insert("o#3".into(), "stale".into());
    let diff = HolderRule::marked_changes(
        &existing,
        &["o#1".into(), "o#2".into()],
        &[("o#1".into(), Some("new".into())), ("o#2".into(), None)],
    );
    assert_eq!(diff.changes.len(), 2);
}

#[test]
fn eight_hours_of_sleep_does_not_make_holder_silent_or_nudge() {
    prw_types::uncounted::reset();
    let t0 = 1_700_000_000;
    let eight_hours = 8 * 3600;
    prw_types::uncounted::tick_at(t0, std::time::Duration::from_secs(0));
    prw_types::uncounted::tick_at(t0 + eight_hours, std::time::Duration::from_secs(0));
    let item = TellItemSnap {
        id: "c1".into(),
        told_at: Some(t0),
        answered: false,
        nudged: false,
    };
    assert!(!HolderRule::decide_silent(
        true,
        &[item],
        None,
        t0 + eight_hours
    ));
    let nudge = HolderRule::decide_nudge(
        &NudgeSnap {
            key: "orders#1".into(),
            for_person: false,
            stopped: false,
            items: vec![NudgeItem {
                id: "c1".into(),
                told_at: t0,
            }],
            now: t0 + eight_hours,
            after: 600,
        },
        " suffix",
    );
    assert!(nudge.is_none());
    prw_types::uncounted::reset();
}

fn tries(first: i64, last: i64) -> Unreached {
    Unreached {
        session: "c-1".into(),
        first,
        last,
    }
}

#[test]
fn a_holder_whose_tries_failed_for_ten_awake_minutes_is_silent() {
    let untold = [TellItemSnap {
        id: "f1".into(),
        told_at: None,
        answered: false,
        nudged: false,
    }];
    let now = 1_000_000;
    let minute = 60;
    let silent =
        |takes, kept: Option<&Unreached>| HolderRule::decide_silent(takes, &untold, kept, now);

    assert!(silent(true, Some(&tries(now - 10 * minute, now))));
    assert!(!silent(true, Some(&tries(now - 9 * minute, now))));
    assert!(!silent(false, Some(&tries(now - 10 * minute, now))));
    assert!(!silent(true, None));
}

#[test]
fn one_failed_try_never_followed_by_another_is_not_silent() {
    let untold = [TellItemSnap {
        id: "f1".into(),
        told_at: None,
        answered: false,
        nudged: false,
    }];
    let now = 1_000_000;
    let once = tries(now - 3600, now - 3600);

    assert!(!HolderRule::decide_silent(true, &untold, Some(&once), now));
}
