use super::*;

#[test]
fn steps_are_read_with_their_owners() {
    let you = |words: &str| PlanStep {
        by: By::You,
        words: words.into(),
    };
    let plan = parse("By hand: walk the flow\nBy hand:\n- You: sign the form\nBy hand: deploy\n");
    assert_eq!(
        plan.steps,
        [you("walk the flow"), you("sign the form"), you("deploy")]
    );
    let plan = parse("- Agent: add the gift flag\n- Agent:\n");
    assert_eq!(
        plan.steps,
        [PlanStep {
            by: By::Agent,
            words: "add the gift flag".into(),
        }]
    );
    let plan = parse(
        "Goal: the gift flag ships\nRepo: api\n- [planned] A cancelled order is refunded\n\n## Steps\n\n- You: check the refund flow\n",
    );
    assert_eq!(plan.steps, [you("check the refund flow")]);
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

#[test]
fn the_build_frame_leads_any_main_to_the_plan_lines_pr_watch_reads() {
    let own = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../skills-prw/prw-pr-implement"
    );
    let frame = prw_guard::Frame {
        step: prw_guard::StepKind::Build,
        kind: prw_core::session::Kind::Plan,
    }
    .text(own);
    let shape = frame
        .split('`')
        .find(|part| part.ends_with("plan-template.md"))
        .expect("the frame names the plan's shape");
    let text = std::fs::read_to_string(shape).unwrap();
    let plan = parse(&text);
    let owners: Vec<By> = plan.steps.iter().map(|step| step.by).collect();
    assert_eq!(owners, [By::Agent, By::You]);
    assert!(plan.repo.is_some() && plan.untested.is_some() && !plan.criteria.is_empty());
    assert!(text.lines().any(|line| line.starts_with("Base:")));
}
