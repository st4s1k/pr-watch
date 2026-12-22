use prw_pr::readat::ReadAt;

use super::*;

#[test]
fn seen_pass_resuming_and_entry_holds() {
    assert_eq!(StartRule::seen_pass(Seen::Short), Pass::Full);
    assert_eq!(
        StartRule::seen_pass(Seen::Mine {
            text_only: true,
            recheck: true,
        }),
        Pass::Description
    );
    assert_eq!(
        StartRule::seen_pass(Seen::Mine {
            text_only: false,
            recheck: true,
        }),
        Pass::MineRecheck
    );
    assert_eq!(
        StartRule::seen_pass(Seen::Others {
            ended: true,
            by_hand: false,
        }),
        Pass::Recheck
    );

    let same_head = ReadAt::of(
        "aaaa111".parse().ok(),
        1,
        StartHeadSnap {
            resume_head: "aaaa111".into(),
            background: true,
            asked: false,
        },
    )
    .unwrap();
    assert!(StartRule::is_resuming(&same_head));

    let moved_head = ReadAt::of("bbbb222".parse().ok(), 1, same_head.value).unwrap();
    assert!(!StartRule::is_resuming(&moved_head));

    let rules = Rules {
        on: true,
        background: true,
        max_lines: None,
        max_per_day: Some(2),
        max_wait: 0,
        quiet: 300,
        hours: None,
    };
    let snap = RoundHoldsSnap {
        now: 1000,
        plan_reset: Some(1500),
        agy_reset: None,
        usage_held: None,
        day_started: Some(2),
        other_ready: false,
    };
    let entry = Entry::default();
    let holds = StartRule::holds_for_entry(&snap, &rules, &entry);
    let reasons: Vec<Reason> = holds.iter().map(|hold| hold.reason).collect();
    assert_eq!(reasons, vec![Reason::Plan, Reason::Limit]);
}

fn quiet_rules() -> Rules {
    Rules {
        on: true,
        background: true,
        max_lines: None,
        max_per_day: None,
        max_wait: 0,
        quiet: 300,
        hours: None,
    }
}

fn free_snap() -> RoundHoldsSnap {
    RoundHoldsSnap {
        now: 1000,
        plan_reset: None,
        agy_reset: None,
        usage_held: None,
        day_started: None,
        other_ready: false,
    }
}

#[test]
fn a_quiet_time_that_ends_now_holds_nothing_and_one_still_running_holds() {
    let waiting = |event_at: i64| crate::queue::Entry {
        at: 1000,
        event_at,
        waiting: crate::queue::Waiting {
            pushes: true,
            unanswered: false,
        },
        ..crate::queue::Entry::default()
    };
    let reasons = |entry: &crate::queue::Entry| {
        StartRule::holds_for_entry(&free_snap(), &quiet_rules(), entry)
            .into_iter()
            .map(|hold| hold.reason)
            .collect::<Vec<_>>()
    };
    assert_eq!(reasons(&waiting(700)), Vec::<Reason>::new());
    assert_eq!(reasons(&waiting(701)), vec![Reason::Quiet]);
}

#[test]
fn a_usage_limit_holds_with_its_name_unless_another_model_is_ready() {
    let held = RoundHoldsSnap {
        usage_held: Some((1600, "5-hour".into())),
        ..free_snap()
    };
    let holds = StartRule::holds_for_entry(&held, &quiet_rules(), &crate::queue::Entry::default());
    assert_eq!(holds.len(), 1);
    assert_eq!(holds[0].reason, Reason::Usage);
    assert_eq!(holds[0].until, Some(1600));
    assert_eq!(holds[0].limit.as_deref(), Some("5-hour"));

    let other = RoundHoldsSnap {
        other_ready: true,
        ..held
    };
    assert_eq!(
        StartRule::holds_for_entry(&other, &quiet_rules(), &crate::queue::Entry::default()),
        Vec::<crate::holds::Hold>::new()
    );
}
