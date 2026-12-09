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
