use super::*;

const NOW: i64 = 1_762_074_000;

fn owed(failed_at: Option<i64>) -> OwedPlan {
    OwedPlan {
        at_plan: true,
        session_live: false,
        yours: true,
        failed_at,
        now: NOW,
    }
}

#[test]
fn an_owed_plan_begins_when_not_tried_yet_or_ten_minutes_after_it_failed() {
    let next = |failed_at| owed(failed_at).next();
    assert_eq!(next(Some(NOT_TRIED)), OwedPlanNext::Begin);
    assert_eq!(next(None), OwedPlanNext::Begin, "a time that does not read");
    assert_eq!(next(Some(NOW - 599)), OwedPlanNext::Wait);
    assert_eq!(next(Some(NOW - 600)), OwedPlanNext::Begin);
}

#[test]
fn an_owed_plan_is_dropped_past_planning_or_with_a_live_session_and_waits_while_not_yours() {
    let mut past = owed(Some(NOW));
    past.at_plan = false;
    past.yours = false;
    assert_eq!(past.next(), OwedPlanNext::Drop);
    let mut live = owed(Some(NOT_TRIED));
    live.session_live = true;
    assert_eq!(live.next(), OwedPlanNext::Drop);
    let mut theirs = owed(Some(NOT_TRIED));
    theirs.yours = false;
    assert_eq!(theirs.next(), OwedPlanNext::Wait);
}
