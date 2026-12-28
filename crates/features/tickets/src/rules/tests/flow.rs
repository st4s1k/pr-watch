use super::*;

fn pr(merged: bool, closed: bool) -> Pr {
    Pr {
        repo: "orders".into(),
        number: prw_types::PrNumber::new(1),
        merged,
        closed,
        state_since: None,
    }
}

fn facts(prs: &[Pr], done: bool) -> Facts<'_> {
    Facts {
        mine: true,
        done,
        prs,
        unread_pr: None,
        blocker: None,
        claimed: false,
        on_it: None,
        reopened: None,
        asked_version: None,
        work: WorkFlags {
            fixing: false,
            finishes: true,
            hand: false,
        },
        flags: TicketFlags {
            strayed: false,
            parts: false,
            part_left: false,
        },
        plan: PlanFlags {
            no_code: false,
            session_live: false,
            local_ran: false,
        },
    }
}

#[test]
fn a_plan_with_no_agent_step_leaves_plan_for_local() {
    let mut yours = facts(&[], false);
    yours.plan.no_code = true;
    let local = Some((
        StepEvent::ByHand,
        "its plan has no step for an agent".to_string(),
    ));
    assert_eq!(yours.event(Step::Plan), local);
    assert_eq!(yours.event(Step::PlanReady), local);
    for step in [Step::Read, Step::Build, Step::Local, Step::MovingJira] {
        assert_eq!(yours.event(step), None, "{step:?}");
    }
    yours.plan.session_live = true;
    assert_eq!(yours.event(Step::Plan), None, "its session still plans");
    assert_eq!(yours.event(Step::PlanReady), local);
    yours.claimed = true;
    assert_eq!(yours.event(Step::PlanReady), None, "you hold it");
}

#[test]
fn a_ticket_with_code_keeps_its_steps() {
    let code = facts(&[], false);
    for step in [Step::Plan, Step::PlanReady] {
        assert_eq!(code.event(step), None, "{step:?}");
    }
    let open = [pr(false, false)];
    let mut opened = facts(&open, false);
    opened.plan.no_code = true;
    assert_eq!(
        opened.event(Step::PlanReady).map(|(event, _)| event),
        Some(StepEvent::PrOpened),
        "a PR of yours is code"
    );
    let mut done = facts(&[], true);
    done.plan.no_code = true;
    assert_eq!(
        done.event(Step::Plan).map(|(event, _)| event),
        Some(StepEvent::AllMerged),
        "Jira says Done"
    );
}

#[test]
fn a_ticket_at_finishing_with_finish_in_jira_off_goes_on_to_moving_in_jira() {
    let merged = [pr(true, true)];
    let mut off = facts(&merged, false);
    off.work.finishes = false;
    assert_eq!(
        off.event(Step::Finishing).map(|(event, _)| event),
        Some(StepEvent::Delivered)
    );
    assert_eq!(off.event(Step::MovingJira), None, "it waits there for Jira");
}

#[test]
fn the_prs_decide_the_step_after_pr() {
    let (open, merged, closed) = (pr(false, false), pr(true, true), pr(false, true));
    assert_eq!(
        facts(std::slice::from_ref(&merged), false)
            .event(Step::Pr)
            .unwrap()
            .0,
        StepEvent::Merged
    );
    assert_eq!(
        facts(std::slice::from_ref(&closed), false)
            .event(Step::Pr)
            .unwrap()
            .0,
        StepEvent::PrClosed
    );
    assert_eq!(
        facts(&[merged.clone(), open.clone()], false).event(Step::Pr),
        None
    );
    assert_eq!(
        facts(&[closed], true).event(Step::Pr).unwrap().0,
        StepEvent::AllMerged
    );
    assert_eq!(
        facts(&[open], true).event(Step::Pr),
        None,
        "an open PR is not over"
    );
    assert_eq!(
        facts(&[merged], false).event(Step::Finishing),
        None,
        "the session finishes it"
    );
    assert_eq!(facts(&[], true).event(Step::Pr), None, "no PR to read");
    assert_eq!(
        facts(&[], true).event(Step::Plan).unwrap().0,
        StepEvent::AllMerged
    );
    assert_eq!(facts(&[], true).event(Step::Done), None, "done stays");
}

#[test]
fn a_done_ticket_reopened_in_jira_goes_back_to_plan() {
    let mut reopened = facts(&[], false);
    assert_eq!(reopened.event(Step::Done), None);
    reopened.reopened = Some("Jira says Reopened: back to Plan".into());
    assert_eq!(
        reopened.event(Step::Done),
        Some((
            StepEvent::Reopened,
            "Jira says Reopened: back to Plan".into()
        ))
    );
    reopened.mine = false;
    assert_eq!(reopened.event(Step::Done), None, "not yours: it stays done");
}

#[test]
fn a_waiting_subtask_goes_on_when_nothing_blocks_it() {
    let mut waiting = facts(&[], false);
    assert_eq!(
        waiting.event(Step::Waits).unwrap().0,
        StepEvent::SiblingDone
    );
    waiting.blocker = Some("ABC-2");
    assert_eq!(waiting.event(Step::Waits), None);
}

#[test]
fn a_waiting_subtask_with_someone_on_it_is_not_yours() {
    let mut waiting = facts(&[], false);
    waiting.on_it = Some("ABC-1: on it by hand: orders #138".into());
    assert_eq!(
        waiting.event(Step::Waits),
        Some((StepEvent::OnIt, "ABC-1: on it by hand: orders #138".into()))
    );
    assert_eq!(waiting.event(Step::NotYours), None, "and stays there");
}

#[test]
fn a_claim_holds_a_ticket_and_its_waiting_subtasks_where_they_are() {
    let mut claimed = facts(&[], false);
    claimed.claimed = true;
    assert_eq!(claimed.event(Step::NotYours), None);
    assert_eq!(claimed.event(Step::Waits), None);
}

#[test]
fn a_ticket_that_is_not_yours_is_left_and_taken_back() {
    let mut theirs = facts(&[], false);
    theirs.mine = false;
    theirs.flags.strayed = true;
    assert_eq!(theirs.event(Step::Build).unwrap().0, StepEvent::Reassigned);
    assert_eq!(theirs.event(Step::Done), None);
    assert_eq!(
        facts(&[], false).event(Step::NotYours).unwrap().0,
        StepEvent::BackOnIt
    );
}

#[test]
fn finishing_with_finish_in_jira_off_goes_to_local_work_when_a_part_is_by_hand() {
    let merged = [pr(true, true)];
    let mut off = facts(&merged, false);
    off.work.finishes = false;
    off.work.hand = true;
    assert_eq!(
        off.event(Step::Finishing).map(|(event, _)| event),
        Some(StepEvent::ByHand)
    );
    off.work.hand = false;
    assert_eq!(
        off.event(Step::Finishing).map(|(event, _)| event),
        Some(StepEvent::Delivered)
    );
    assert_eq!(
        off.event(Step::Local),
        None,
        "it waits there for its session"
    );
}

#[test]
fn closed_in_jira_local_work_with_no_pr_is_done_once_no_session_works_on_it() {
    let mut closed = facts(&[], true);
    assert_eq!(
        closed.event(Step::Local),
        Some((StepEvent::AllMerged, "Jira says Done".into()))
    );
    closed.plan.session_live = true;
    assert_eq!(
        closed.event(Step::Local),
        None,
        "its session says how it went"
    );
    assert_eq!(
        facts(&[pr(false, false)], true).event(Step::Local),
        None,
        "an open PR is not over"
    );
    assert_eq!(facts(&[], false).event(Step::Local), None, "still open");
}

#[test]
fn closed_in_jira_a_fix_at_local_work_is_done_only_after_its_session_was_started() {
    let mut fix = facts(&[], true);
    fix.work.fixing = true;
    assert_eq!(fix.event(Step::Local), None, "nobody worked on it yet");
    fix.plan.local_ran = true;
    assert_eq!(
        fix.event(Step::Local),
        Some((StepEvent::AllMerged, "Jira says Done".into()))
    );
}

#[test]
fn closed_in_jira_local_work_waits_for_a_pr_that_could_not_be_read() {
    let mut closed = facts(&[], true);
    closed.unread_pr = Some("ops#7");
    let at = |step| At {
        key: "PRJ-1",
        step,
        version: 1,
    };
    assert_eq!(closed.event(Step::Local), None);
    assert_eq!(
        closed.unread_line(&at(Step::Local)).as_deref(),
        Some("PRJ-1: stays at Local work: what is stored about ops#7 could not be read")
    );
    assert_eq!(closed.unread_line(&at(Step::Build)), None);
    closed.plan.session_live = true;
    assert_eq!(
        closed.unread_line(&at(Step::Local)),
        None,
        "its session works"
    );
}

#[test]
fn one_not_yours_read_moves_nothing_and_two_move_to_not_yours() {
    let mut theirs = facts(&[], false);
    theirs.mine = false;
    for step in [Step::Build, Step::Test] {
        assert_eq!(theirs.event(step), None, "{step:?}");
    }
    theirs.flags.strayed = true;
    for step in [Step::Build, Step::Test] {
        assert_eq!(theirs.event(step).unwrap().0, StepEvent::Reassigned);
    }
}

#[test]
fn back_from_not_yours_with_an_open_pr_of_yours_goes_to_pr() {
    let mut open = pr(false, false);
    open.number = prw_types::PrNumber::new(287);
    assert_eq!(
        facts(std::slice::from_ref(&open), false).event(Step::NotYours),
        Some((StepEvent::PrOpened, "a PR of yours is open: #287".into()))
    );
    assert_eq!(
        facts(&[], false).event(Step::NotYours).unwrap().0,
        StepEvent::BackOnIt
    );
    for ended in [pr(true, true), pr(false, true)] {
        assert_eq!(
            facts(&[ended], false).event(Step::NotYours).unwrap().0,
            StepEvent::BackOnIt
        );
    }
}

#[test]
fn an_open_pr_of_yours_moves_a_working_ticket_to_pr() {
    let open = [pr(false, false)];
    for step in [Step::Plan, Step::PlanReady, Step::Build, Step::Test] {
        assert_eq!(
            facts(&open, false).event(step).unwrap().0,
            StepEvent::PrOpened,
            "{step:?}"
        );
        let mut claimed = facts(&open, false);
        claimed.claimed = true;
        assert_eq!(claimed.event(step), None, "{step:?} claimed");
        let mut parts = facts(&open, false);
        parts.flags.parts = true;
        assert_eq!(parts.event(step), None, "{step:?} parts");
    }
    for step in [Step::Read, Step::Waits] {
        let event = facts(&open, false).event(step).map(|(event, _)| event);
        assert_ne!(event, Some(StepEvent::PrOpened), "{step:?}");
    }
}

#[test]
fn an_open_pr_of_yours_moves_a_ticket_at_over_to_pr() {
    let mut open = pr(false, false);
    open.number = prw_types::PrNumber::new(288);
    let prs = [pr(false, true), open];
    assert_eq!(
        facts(&prs, false).event(Step::Over),
        Some((StepEvent::PrOpened, "a PR of yours is open: #288".into()))
    );
    for ended in [pr(false, true), pr(true, true)] {
        assert_eq!(facts(&[ended], false).event(Step::Over), None);
    }
    let mut claimed = facts(&prs, false);
    claimed.claimed = true;
    assert_eq!(claimed.event(Step::Over), None, "claimed");
    let mut theirs = facts(&prs, false);
    theirs.mine = false;
    assert_eq!(theirs.event(Step::Over), None, "not yours");
    let mut parts = facts(&prs, false);
    parts.flags.parts = true;
    assert_eq!(parts.event(Step::Over), None, "parts");
}

fn stood(step: Step) -> At<'static> {
    At {
        key: "PRJ-1",
        step,
        version: 7,
    }
}

#[test]
fn a_merged_pr_moves_to_finishing_from_its_read_and_tells_the_session_to_finish() {
    let merged = [pr(true, true)];
    let decision = facts(&merged, false).decide(&stood(Step::Pr), &crate::step::table(), false);
    assert_eq!(
        decision.changes,
        vec![
            Change::Move(Move {
                tbl: "step",
                key: "PRJ-1".into(),
                event: "merged",
                by: Who::Check,
                why: "its last PR merged".into(),
                job_kind: Some(prw_core::session::Kind::Build.word()),
                read: 7,
            }),
            Change::Note {
                kind: "owes-finish",
                key: "PRJ-1".into(),
                value: serde_json::Value::from(1),
            },
        ]
    );
    assert_eq!(
        decision.actions,
        vec![
            Action::Log("PRJ-1: pr → finishing: its last PR merged".into()),
            Action::TellOwed(OwedWord::Finish)
        ]
    );
    let closed = [pr(false, true)];
    let over = facts(&closed, false).decide(&stood(Step::Pr), &crate::step::table(), false);
    assert_eq!(
        over.changes,
        vec![Change::Move(Move {
            tbl: "step",
            key: "PRJ-1".into(),
            event: "pr_closed",
            by: Who::Check,
            why: "its last PR closed".into(),
            job_kind: None,
            read: 7,
        })]
    );
}

#[test]
fn back_from_not_yours_with_an_open_pr_the_live_session_is_told_to_go_on() {
    let table = crate::step::table();
    let open = [pr(false, false)];
    let from = |step: Step, session_live: bool| {
        let mut yours = facts(&open, false);
        yours.plan.session_live = session_live;
        yours.decide(&stood(step), &table, false)
    };

    let back = from(Step::NotYours, true);
    let [Change::Move(step), Change::Note { kind, key, .. }] = &back.changes[..] else {
        panic!("{:?}", back.changes);
    };
    assert_eq!((step.event, step.read), ("pr_opened", 7));
    assert_eq!((*kind, key.as_str()), ("owes-yours-again", "PRJ-1"));
    assert_eq!(
        back.actions,
        [
            Action::Log("PRJ-1: not_yours → pr: a PR of yours is open: #1".into()),
            Action::TellOwed(OwedWord::YoursAgain),
        ]
    );

    for (step, session_live) in [
        (Step::NotYours, false),
        (Step::Plan, true),
        (Step::Build, true),
        (Step::Over, true),
    ] {
        let quiet = from(step, session_live);
        assert_eq!(quiet.changes.len(), 1, "{step:?}: {:?}", quiet.changes);
        assert!(
            matches!(&quiet.actions[..], [Action::Log(_)]),
            "{step:?}: {:?}",
            quiet.actions
        );
    }
}

#[test]
fn a_reopened_ticket_restarts_its_fix_and_a_freed_subtask_begins_its_plan() {
    let table = crate::step::table();
    let mut reopened = facts(&[], false);
    reopened.reopened = Some("Jira says Reopened: back to Plan".into());
    assert_eq!(
        reopened
            .decide(&stood(Step::Done), &table, false)
            .actions
            .last(),
        Some(&Action::RestartFix)
    );
    let freed = facts(&[], false).decide(&stood(Step::Waits), &table, true);
    let [Change::Move(step), Change::Note { kind, key, value }] = &freed.changes[..] else {
        panic!("{:?}", freed.changes);
    };
    assert_eq!((step.event, step.read), ("sibling_done", 7));
    assert_eq!((*kind, key.as_str()), ("owes-plan", "PRJ-1"));
    assert_eq!(*value, serde_json::Value::from(0), "not tried yet");
    assert_eq!(freed.actions.last(), Some(&Action::BeginPlan));
}

#[test]
fn a_waiting_subtask_that_is_not_yours_goes_to_not_yours_and_never_to_plan() {
    let mut theirs = facts(&[], false);
    theirs.mine = false;
    assert_eq!(theirs.event(Step::Waits), None, "one read is not enough");
    theirs.flags.strayed = true;
    assert_eq!(
        theirs.event(Step::Waits).map(|(event, _)| event),
        Some(StepEvent::Reassigned)
    );
}

#[test]
fn a_sibling_move_waits_for_the_siblings_pass_and_the_rest_for_the_first() {
    let table = crate::step::table();
    let merged = [pr(true, true)];
    assert_eq!(
        facts(&[], false).decide(&stood(Step::Waits), &table, false),
        Decision::default()
    );
    assert_eq!(
        facts(&merged, false).decide(&stood(Step::Pr), &table, true),
        Decision::default()
    );
}

fn ended_with(asked: Option<i64>) -> [(&'static str, Decision); 3] {
    let table = crate::step::table();
    let closed = [pr(false, true)];
    let mut done = facts(&[], true);
    done.asked_version = asked;
    let mut over = facts(&closed, false);
    over.asked_version = asked;
    let mut theirs = facts(&[], false);
    theirs.mine = false;
    theirs.flags.strayed = true;
    theirs.asked_version = asked;
    [
        (
            "all_merged",
            done.decide(&stood(Step::Build), &table, false),
        ),
        ("pr_closed", over.decide(&stood(Step::Pr), &table, false)),
        (
            "reassigned",
            theirs.decide(&stood(Step::Build), &table, false),
        ),
    ]
}

#[test]
fn a_move_that_ends_the_ticket_answers_its_open_question_in_the_same_changes() {
    for (event, decision) in ended_with(Some(3)) {
        let [Change::Move(step), Change::Move(question), Change::Clear { kind, key }] =
            &decision.changes[..]
        else {
            panic!("{event}: {:?}", decision.changes);
        };
        assert_eq!((step.tbl, step.event, step.read), ("step", event, 7));
        assert_eq!(
            (question.tbl, question.event, question.read),
            ("question", "answer", 3)
        );
        assert_eq!((question.by, question.key.as_str()), (Who::App, "PRJ-1"));
        assert_eq!((*kind, key.as_str()), ("ticket-reply", "PRJ-1"));
        assert_eq!(decision.actions.last(), Some(&Action::MirrorRound));
    }
}

#[test]
fn a_move_that_ends_a_ticket_with_no_open_question_only_moves_the_step() {
    for (event, decision) in ended_with(None) {
        assert_eq!(decision.changes.len(), 1, "{event}");
        assert!(!decision.actions.contains(&Action::MirrorRound), "{event}");
    }
}

#[test]
fn a_move_that_does_not_end_the_ticket_leaves_its_question_open() {
    let open = [pr(false, false)];
    let mut opened = facts(&open, false);
    opened.asked_version = Some(3);
    let decision = opened.decide(&stood(Step::Build), &crate::step::table(), false);
    assert_eq!(decision.changes.len(), 1, "{:?}", decision.changes);
    assert!(!decision.actions.contains(&Action::MirrorRound));
}

#[test]
fn a_part_left_with_no_pr_holds_a_merged_ticket_at_pr() {
    let (merged, closed) = ([pr(true, true)], [pr(false, true)]);
    let event = |prs: &[Pr], done: bool, part_left: bool| {
        let mut left = facts(prs, done);
        left.flags.part_left = part_left;
        left.event(Step::Pr).map(|(event, _)| event)
    };
    assert_eq!(event(&merged, false, true), None);
    assert_eq!(event(&merged, false, false), Some(StepEvent::Merged));
    assert_eq!(
        event(&merged, true, true),
        Some(StepEvent::AllMerged),
        "Jira says Done"
    );
    assert_eq!(event(&closed, false, true), Some(StepEvent::PrClosed));
}

#[test]
fn flow_leaving_waiting_for_gate_clears_ticket_gate_note() {
    let table = crate::step::table();
    let done = facts(&[], true).decide(&stood(Step::WaitingForGate), &table, false);
    assert!(
        done.changes.contains(&Change::Clear {
            kind: crate::ticket::GATE_NOTE,
            key: "PRJ-1".into(),
        }),
        "AllMerged clears ticket-gate: {:?}",
        done.changes
    );
    let mut theirs = facts(&[], false);
    theirs.mine = false;
    theirs.flags.strayed = true;
    let reassigned = theirs.decide(&stood(Step::WaitingForGate), &table, false);
    assert!(
        reassigned.changes.contains(&Change::Clear {
            kind: crate::ticket::GATE_NOTE,
            key: "PRJ-1".into(),
        }),
        "Reassigned clears ticket-gate: {:?}",
        reassigned.changes
    );
}
