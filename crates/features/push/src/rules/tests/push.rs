use prw_store::decision::Change;

use super::*;

fn sha(s: &str) -> CommitSha {
    s.parse().unwrap()
}

fn push_read(pushed: Option<CommitSha>) -> ReadAt<PushSnap> {
    ReadAt::of(
        Some(sha("aaaa111")),
        2,
        PushSnap {
            job: "push-o#1-1".into(),
            staged_head: Some(sha("aaaa111")),
            pushed_head: pushed,
            holder_id: Some("fix-1".into()),
            staged_items: vec![StagedItemSnap {
                id: "f1".into(),
                version: 3,
            }],
            written_replies: vec![PushReplySnap {
                id: 7,
                thread: "t-1".into(),
                version: 1,
                mark: "t-1".into(),
            }],
            has_read_tree: true,
            rebased_from: vec!["0000999".into()],
        },
    )
    .unwrap()
}

#[test]
fn pushed_outcome_advances_items_and_replies_and_is_deterministic() {
    let first_read = push_read(Some(sha("bbbb222")));
    let decision = PushRule::decide_outcome(&first_read, &Outcome::Pushed, "o#1", 100);
    let second = PushRule::decide_outcome(&first_read, &Outcome::Pushed, "o#1", 100);
    assert_eq!(decision.changes, second.changes);
    assert_eq!(decision.actions, second.actions);
    assert!(decision
        .actions
        .iter()
        .any(|a| matches!(a, PushAction::MovePicture { head, level: false } if head.as_str() == "bbbb222")));
    assert!(decision
        .actions
        .iter()
        .any(|a| matches!(a, PushAction::RecordPushed { .. })));
    assert!(decision.actions.contains(&PushAction::ClearStaged));
    assert!(decision.changes.iter().any(|c| matches!(
        c,
        Change::NoteText {
            kind: RebasedFrom::NOTE,
            value,
            ..
        } if value == "aaaa111 0000999"
    )));
    assert!(decision.actions.iter().any(|a| matches!(
        a,
        PushAction::MoveItem {
            id,
            change: Change::Move(m)
        } if id == "f1" && m.tbl == ITEM && m.event == "push"
    )));
    assert!(decision.actions.iter().any(|a| matches!(
        a,
        PushAction::MoveReply {
            id: 7,
            change: Change::Move(m)
        } if m.tbl == Say::TABLE && m.event == "due"
    )));
}

#[test]
fn check_pushing_gates_non_pushing_states() {
    assert!(PushRule::check_pushing("o#1", Some(Pr::Pushing)).is_ok());
    assert!(PushRule::check_pushing("o#1", Some(Pr::InReview)).is_err());
    assert!(PushRule::check_pushing("o#1", None).is_err());
}

#[test]
fn lost_lease_unstages_drops_replies_clears_notes_and_records_lost() {
    let read = push_read(None);
    let decision = PushRule::decide_outcome(&read, &Outcome::LeaseLost, "o#1", 100);
    assert!(decision.actions.iter().any(|a| matches!(
        a,
        PushAction::MoveItem {
            id,
            change: Change::Move(m)
        } if id == "f1" && m.tbl == ITEM && m.event == "unstage"
    )));
    assert!(decision.actions.iter().any(|a| matches!(
        a,
        PushAction::MoveReply {
            id: 7,
            change: Change::Move(m)
        } if m.tbl == Say::TABLE && m.event == "drop"
    )));
    assert!(decision
        .changes
        .iter()
        .any(|c| matches!(c, Change::NoteText { kind: LOST, value, .. } if value == "aaaa111")));
    assert!(decision.actions.contains(&PushAction::ForgetReadTree));
    assert!(decision.actions.contains(&PushAction::ForgetTold {
        session_id: "fix-1".into()
    }));
}

#[test]
fn refused_push_keeps_staged_items_and_moves_to_your_call() {
    let read = push_read(None);
    let decision =
        PushRule::decide_outcome(&read, &Outcome::Refused("workflow".into()), "o#1", 100);
    assert!(!decision.actions.contains(&PushAction::ClearStaged));
    assert!(decision.actions.contains(&PushAction::MovePrYourCall {
        job: "push-o#1-1".into(),
        because: "workflow".into(),
    }));
}

#[test]
fn should_amend_checks_staged_or_differing_message() {
    assert!(PushRule::should_amend(true, None, None));
    assert!(!PushRule::should_amend(false, Some("same"), Some("same")));
    assert!(PushRule::should_amend(false, Some("new"), Some("old")));
}

#[test]
fn a_push_with_no_branch_kept_is_refused() {
    assert!(PushRule::check_branch("o#1", "").is_err());
    assert!(PushRule::check_branch("o#1", "PRJ-1-work").is_ok());
}

#[test]
fn a_landed_push_keeps_its_replies_marks_and_what_the_session_was_told() {
    let read = push_read(Some(sha("bbbb222")));
    let decision = PushRule::decide_outcome(&read, &Outcome::Pushed, "o#1", 100);
    for kind in [items::SAID, Thread::SAID_FOR, Thread::READ] {
        assert!(
            !decision.changes.iter().any(
                |change| matches!(change, Change::Clear { kind: cleared, .. } if *cleared == kind)
            ),
            "{kind}"
        );
    }
    assert!(!decision
        .actions
        .iter()
        .any(|action| matches!(action, PushAction::ForgetTold { .. })));
}

#[test]
fn a_lost_lease_with_no_written_reply_forgets_nothing_the_session_was_told() {
    let mut read = push_read(Some(sha("bbbb222")));
    read.value.written_replies.clear();
    let decision = PushRule::decide_outcome(&read, &Outcome::LeaseLost, "o#1", 100);
    assert!(!decision
        .actions
        .iter()
        .any(|action| matches!(action, PushAction::ForgetTold { .. })));
}
