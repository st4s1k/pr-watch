use super::*;

#[test]
fn a_span_over_its_budget_gives_the_over_and_one_under_gives_none() {
    let budget = Budget::of(BUDGETS, "github.call").unwrap();
    assert!(budget.passed_by(9_999.0).is_none());
    let over = budget.passed_by(12_000.0).unwrap();
    assert_eq!((over.words, over.limit), ("A GitHub call", "10 s"));
}

#[test]
fn a_span_with_no_budget_is_never_over() {
    assert!(Budget::ms_of("window.lag").is_none());
    assert_eq!(Budget::ms_of("check.round"), Some(120_000.0));
}

#[test]
fn a_span_is_slowed_by_the_computer_only_when_it_is_busy_and_the_own_time_is_within_budget() {
    let budget = Budget::of(BUDGETS, "window.frame").unwrap();
    assert!(budget.slowed_by_the_computer(Some(9.0), true));
    assert!(budget.slowed_by_the_computer(Some(100.0), true));
    assert!(!budget.slowed_by_the_computer(Some(9.0), false));
    assert!(!budget.slowed_by_the_computer(Some(101.0), true));
    assert!(!budget.slowed_by_the_computer(None, true));
}

#[test]
fn is_over_skips_frames_slowed_by_a_busy_computer() {
    let budget = Budget::of(BUDGETS, "window.frame").unwrap();
    assert!(!budget.is_over(99.0, Some(99.0), false));
    assert!(!budget.is_over(526.6, Some(4.0), true));
    assert!(!budget.is_over(526.6, Some(100.0), true));
    assert!(budget.is_over(150.0, Some(4.0), false));
    assert!(budget.is_over(150.0, Some(122.0), true));
    assert!(budget.is_over(150.0, None, true));
}
