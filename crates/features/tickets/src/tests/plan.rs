use super::*;

#[test]
fn by_hand_line_first_counts_empty_is_none() {
    let plan = parse("By hand: walk the flow\nBy hand: another\n");
    assert_eq!(plan.hand.as_deref(), Some("walk the flow"));
    assert_eq!(parse("By hand:\n").hand, None);
    assert_eq!(
        parse("By hand:   \nBy hand: later\n").hand.as_deref(),
        Some("later")
    );
}

#[test]
fn the_plan_lines_and_criteria_are_read_and_the_first_of_each_counts() {
    let plan = parse(
            "Repo: api\nWhy this repo: it owns orders\nRepo: web\nAlso in: web: the Cancel button\n\
             Also in: nowhere:\nMerges first: api\nAlso needs: a queue\nTests not run here: needs Kafka\n\
             Not run by CI: the e2e suite\n- [planned] A cancelled order is refunded\n  Test: cancels_refund\n\
             - [done] A cancelled order closes\n- [started] not a criterion\nTest: not under a criterion\n",
        );
    assert_eq!(plan.repo.as_deref(), Some("api"));
    assert_eq!(plan.why.as_deref(), Some("it owns orders"));
    assert_eq!(plan.needs.as_deref(), Some("a queue"));
    assert_eq!(plan.untested.as_deref(), Some("needs Kafka"));
    assert_eq!(plan.not_by_ci.as_deref(), Some("the e2e suite"));
    assert_eq!(plan.first.as_deref(), Some("api"));
    assert_eq!(
        plan.also,
        [("web".to_string(), "the Cancel button".to_string())]
    );
    assert_eq!(plan.criteria.len(), 2);
    assert_eq!(plan.criteria[0].test.as_deref(), Some("cancels_refund"));
    assert_eq!(plan.criteria[1].test, None);
    assert_eq!(plan.criteria[1].status, "done");
}
