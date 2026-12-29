use super::*;

#[test]
fn start_step_gate_resumes_stopped_only_for_you() {
    assert_eq!(
        StartPlan::step_gate("PRJ-1", Some("stopped"), true, false, false),
        StepGate::Resume
    );
    assert_eq!(
        StartPlan::step_gate("PRJ-1", Some("stopped"), false, false, false),
        StepGate::Refused("PRJ-1 is already stopped".into())
    );
}

#[test]
fn start_step_gate_handles_reopen_ended_and_active_steps() {
    assert_eq!(
        StartPlan::step_gate("PRJ-1", Some("plan"), false, true, false),
        StepGate::Reopen
    );
    assert_eq!(
        StartPlan::step_gate("PRJ-1", Some("plan"), true, false, true),
        StepGate::Ended
    );
    assert_eq!(
        StartPlan::step_gate("PRJ-1", Some("plan"), true, true, true),
        StepGate::Ended
    );
    assert_eq!(
        StartPlan::step_gate("PRJ-1", Some("plan_ready"), true, false, false),
        StepGate::Refused("PRJ-1 is already plan ready".into())
    );
}

#[test]
fn start_hold_and_row_gates_check_claims_ownership_and_origin() {
    assert_eq!(
        StartPlan::hold_gate(Some("held"), Some("pr"), None),
        Some("held".into())
    );
    assert_eq!(
        StartPlan::row_gate("PRJ-1", RowOwner::Missing, true, false, None),
        RowGate::NotAmongYours
    );
    assert_eq!(
        StartPlan::row_gate("PRJ-1", RowOwner::NotMine, true, false, None),
        RowGate::Refused("PRJ-1 is not yours in Jira".into())
    );
    assert_eq!(
        StartPlan::row_gate("PRJ-1", RowOwner::Mine, true, true, Some("on origin")),
        RowGate::Refused("on origin".into())
    );
    assert_eq!(
        StartPlan::row_gate("PRJ-1", RowOwner::Mine, false, true, Some("on origin")),
        RowGate::Ok
    );
}

#[test]
fn begin_plan_guard_checks_live_session_on_it_and_last_session() {
    let guard = |live, on_it, has_last| {
        BeginPlanGuard {
            has_live_session: live,
            on_it,
            has_last,
        }
        .decide()
    };
    assert_eq!(guard(true, None, true), BeginPlanOutcome::TellLive);
    assert_eq!(
        guard(false, Some("PRJ-1: open PR"), true),
        BeginPlanOutcome::Refused("PRJ-1: open PR".into())
    );
    assert_eq!(guard(false, None, true), BeginPlanOutcome::GoOnLast);
    assert_eq!(guard(false, None, false), BeginPlanOutcome::LaunchFresh);
}

#[test]
fn pick_up_builds_from_plan_only_when_step_is_build_or_test() {
    assert!(PickUp::should_build_from_plan(
        Kind::Plan,
        Some(Step::Build)
    ));
    assert!(PickUp::should_build_from_plan(Kind::Plan, Some(Step::Test)));
    assert!(!PickUp::should_build_from_plan(
        Kind::Build,
        Some(Step::Build)
    ));
    assert!(!PickUp::should_build_from_plan(
        Kind::Plan,
        Some(Step::Plan)
    ));
}

#[test]
fn build_plan_chooses_resume_from_plan_or_no_session_and_joins_told() {
    assert_eq!(
        BuildPlan::choice("PRJ-1", None, None),
        BuildChoice::NoSession(
            "PRJ-1: building; no session of PR Watch's is on it to go on".into()
        )
    );
    assert_eq!(
        BuildPlan::choice("PRJ-1", Some("s1"), Some(Kind::Build)),
        BuildChoice::ResumeBuild("PRJ-1: building, session s1 goes on".into())
    );
    assert_eq!(
        BuildPlan::choice("PRJ-1", Some("p1"), Some(Kind::Plan)),
        BuildChoice::FromPlan("p1".into())
    );
    assert_eq!(
        BuildPlan::build_ask("Build it".into(), Some("note".into())),
        "Build it\nnote"
    );
}

#[test]
fn rework_guard_checks_holds_only_when_stopped() {
    assert_eq!(ReworkPlan::guard(false, Some("held"), None), None);
    assert_eq!(
        ReworkPlan::guard(true, None, Some("open pr")),
        Some("open pr".into())
    );
}

#[test]
fn rework_resume_step_picks_ended_running_fresh_or_missing() {
    assert_eq!(
        ReworkPlan::resume_step("orders#9", Some("s1"), true, true),
        ReworkResume::ResumeSession("orders#9: session s1 goes on".into())
    );
    assert_eq!(
        ReworkPlan::resume_step("orders#9", Some("s1"), false, true),
        ReworkResume::AlreadyRunning("orders#9: session s1 goes on".into())
    );
    assert_eq!(
        ReworkPlan::resume_step("orders#9", None, false, true),
        ReworkResume::FreshPlan
    );
    assert_eq!(
        ReworkPlan::resume_step("orders#9", None, false, false),
        ReworkResume::MissingSession("orders#9: no build session to resume".into())
    );
}

#[test]
fn pr_filter_stops_reworking_and_resumes_stopped_reworking() {
    assert!(PrFilter::should_stop("reworking"));
    assert!(!PrFilter::should_stop("stopped"));
    assert!(PrFilter::should_resume(true, Some(PrState::Reworking)));
    assert!(!PrFilter::should_resume(false, Some(PrState::Reworking)));
    assert!(!PrFilter::should_resume(true, Some(PrState::InReview)));
}

#[test]
fn start_step_gate_allows_none_and_refuses_active_step() {
    assert_eq!(
        StartPlan::step_gate("PRJ-1", None, true, false, false),
        StepGate::Continue
    );
    assert_eq!(
        StartPlan::step_gate("PRJ-1", Some("not_yours"), true, false, false),
        StepGate::Refused("PRJ-1 is already not yours".into())
    );
}

#[test]
fn start_hold_gate_prefers_claim_then_pr_hold_then_teammate() {
    assert_eq!(
        StartPlan::hold_gate(None, Some("pr held"), Some("teammate")),
        Some("pr held".into())
    );
    assert_eq!(
        StartPlan::hold_gate(None, None, Some("teammate")),
        Some("teammate".into())
    );
    assert_eq!(StartPlan::hold_gate(None, None, None), None);
}

#[test]
fn pick_up_never_builds_from_plan_for_done_or_pr_steps() {
    assert!(!PickUp::should_build_from_plan(Kind::Plan, Some(Step::Pr)));
    assert!(!PickUp::should_build_from_plan(Kind::Plan, None));
}

#[test]
fn build_plan_uses_plain_word_without_told_notes() {
    assert_eq!(BuildPlan::build_ask("Build".into(), None), "Build");
}

#[test]
fn pr_filter_skips_non_reworking_and_live_prs() {
    assert!(!PrFilter::should_stop("fixing"));
    assert!(!PrFilter::should_resume(true, None));
}

#[test]
fn a_plan_reopens_only_while_its_reopen_waits() {
    assert_eq!(
        StartPlan::step_gate("PRJ-1", Some("plan"), false, false, false),
        StepGate::Refused("PRJ-1 is already plan".into())
    );
}

#[test]
fn restart_facts_pick_release_or_fresh_only_for_open_unmerged_own_task_or_stale_done() {
    let decide = |you, jira_done, own_task, step_word, prs| {
        RestartFacts {
            you,
            jira_done,
            own_task,
            step_word,
            prs,
        }
        .decide()
    };
    assert_eq!(
        decide(true, false, true, Some("not_yours"), TicketPrState::Nothing),
        RestartAction::RestartFresh
    );
    assert_eq!(
        decide(true, false, true, Some("not_yours"), TicketPrState::Open),
        RestartAction::ReleaseOwn
    );
    assert_eq!(
        decide(true, false, true, Some("not_yours"), TicketPrState::Ended),
        RestartAction::None
    );
    assert_eq!(
        decide(true, false, false, Some("done"), TicketPrState::Nothing),
        RestartAction::RestartFresh
    );
    assert_eq!(
        decide(true, false, false, Some("done"), TicketPrState::Ended),
        RestartAction::None
    );
    assert_eq!(
        decide(true, true, false, Some("done"), TicketPrState::Nothing),
        RestartAction::None
    );
    assert_eq!(
        decide(
            false,
            false,
            true,
            Some("not_yours"),
            TicketPrState::Nothing
        ),
        RestartAction::None
    );
}

#[test]
fn resume_at_preserves_pr_and_conversation_backed_steps() {
    assert_eq!(ResumeAt::step(Some(Step::Pr), false), Step::Pr);
    assert_eq!(ResumeAt::step(Some(Step::Build), true), Step::Build);
    assert_eq!(ResumeAt::step(Some(Step::Test), true), Step::Test);
    assert_eq!(ResumeAt::step(Some(Step::Plan), true), Step::Plan);
    assert_eq!(ResumeAt::step(Some(Step::Build), false), Step::Read);
    assert_eq!(ResumeAt::step(Some(Step::WaitingForGate), true), Step::Read);
}
