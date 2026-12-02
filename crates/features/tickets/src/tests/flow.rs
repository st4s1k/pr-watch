use super::*;

fn pr(merged: bool, closed: bool) -> Pr {
    Pr {
        repo: "orders".into(),
        number: "1".into(),
        merged,
        closed,
    }
}

fn facts<'a>(prs: &'a [Pr], done: bool) -> Facts<'a> {
    Facts {
        mine: true,
        done,
        prs,
        blocker: None,
        claimed: false,
        on_it: None,
        reopened: None,
        fixing: false,
        finishes: true,
        hand: false,
    }
}

#[test]
fn a_ticket_at_finishing_with_finish_in_jira_off_goes_on_to_moving_in_jira() {
    let merged = [pr(true, true)];
    let mut off = facts(&merged, false);
    off.finishes = false;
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
        Some((StepEvent::Reopened, "Jira says Reopened: back to Plan"))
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
        Some((StepEvent::OnIt, "ABC-1: on it by hand: orders #138"))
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
    off.finishes = false;
    off.hand = true;
    assert_eq!(
        off.event(Step::Finishing).map(|(event, _)| event),
        Some(StepEvent::ByHand)
    );
    off.hand = false;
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
