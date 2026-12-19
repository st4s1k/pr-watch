use super::*;

const LIMIT: i64 = 2 * 3600;

#[test]
fn a_stay_is_late_after_its_limit_once_and_not_when_old() {
    assert!(!FinishCheck::due(LIMIT - 1, 0, LIMIT, None));
    assert!(FinishCheck::due(LIMIT, 0, LIMIT, None));
    assert!(!FinishCheck::due(LIMIT + 60, 0, LIMIT, Some(0)));
    assert!(FinishCheck::due(LIMIT, 100, LIMIT, Some(0)));
    assert!(!FinishCheck::due(LIMIT + LATE_STALE + 1, 0, LIMIT, None));
}

#[test]
fn due_accepts_stale_boundary_inclusively() {
    assert!(FinishCheck::due(LIMIT + LATE_STALE, 0, LIMIT, None));
}

#[test]
fn decide_moves_untold_and_overdue_and_skips_early_told() {
    assert_eq!(
        FinishCheck::decide(false, false),
        LateOutcome::Untold("no session of PR Watch's is on it")
    );
    assert_eq!(
        FinishCheck::decide(true, true),
        LateOutcome::Overdue("its session did not finish the delivery")
    );
    assert_eq!(FinishCheck::decide(true, false), LateOutcome::KeepWaiting);
}

#[test]
fn due_skips_when_already_reported_at_same_since() {
    assert!(!FinishCheck::due(LIMIT, 100, LIMIT, Some(100)));
}

#[test]
fn report_what_names_ticket_and_merged_pr() {
    assert_eq!(
        FinishCheck::report_what("PRJ-1", "167"),
        "PRJ-1: its session did not finish the delivery after PR #167 merged"
    );
}

#[test]
fn report_detail_names_ticket_and_limit_hours() {
    assert_eq!(
        FinishCheck::report_detail("PRJ-1", LIMIT),
        "It did not say `step PRJ-1 done` within 2 hours of the merge."
    );
}
