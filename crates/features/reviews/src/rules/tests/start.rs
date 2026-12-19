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
    let reasons: Vec<&str> = holds.iter().map(|h| h.reason.as_str()).collect();
    assert_eq!(reasons, vec!["plan", "limit"]);
}
