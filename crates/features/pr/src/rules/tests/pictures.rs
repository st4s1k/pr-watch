use prw_core::table::Who;
use prw_store::decision::Change;

use super::*;
use crate::picture::tests::{approved, mine};
use crate::picture::PrFlags;
use crate::pr::table;

#[test]
fn unsure_picture_moves_nothing_and_running_decide_twice_after_move_is_empty() {
    let table = table();
    let mut unsure = mine();
    unsure.flags = PrFlags {
        unsure: true,
        ..PrFlags::default()
    };
    let verdict = PicturesRule::decide_settle(&PictureSnap {
        key: "o#1",
        state: Pr::InReview,
        state_ended: false,
        version: 2,
        picture: &unsure,
        held_asked: None,
        table: &table,
    });
    assert_eq!(verdict.decision.changes, Vec::new());

    let ready = approved(mine());
    let first = PicturesRule::decide_settle(&PictureSnap {
        key: "o#1",
        state: Pr::WaitsForApproval,
        state_ended: false,
        version: 3,
        picture: &ready,
        held_asked: None,
        table: &table,
    });
    assert_eq!(
        first.decision.actions,
        vec![
            PictureAction::Entered(Pr::Merging),
            PictureAction::TakeWaiting
        ]
    );
    assert!(matches!(first.decision.changes[0], Change::Move(_)));

    let second = PicturesRule::decide_settle(&PictureSnap {
        key: "o#1",
        state: Pr::Merging,
        state_ended: false,
        version: 4,
        picture: &ready,
        held_asked: None,
        table: &table,
    });
    assert_eq!(second.decision.changes, Vec::new());
}

#[test]
fn release_held_records_zero_then_moves_to_in_review_when_requested() {
    let mut pic = Picture {
        key: "o#2".into(),
        ..Picture::default()
    };
    let (next, note) = PicturesRule::decide_release_held("o#2", &pic, None);
    assert_eq!(next, None);
    assert!(matches!(
        note,
        Some(Change::NoteText { ref value, .. }) if value == "0"
    ));

    pic.flags.review_requested = true;
    let table = table();
    let verdict = PicturesRule::decide_settle(&PictureSnap {
        key: "o#2",
        state: Pr::Held,
        state_ended: false,
        version: 5,
        picture: &pic,
        held_asked: Some("0"),
        table: &table,
    });
    assert_eq!(verdict.decision.changes.len(), 2);
    assert!(matches!(verdict.decision.changes[0], Change::Clear { .. }));
    assert!(matches!(
        verdict.decision.changes[1],
        Change::Move(ref m) if m.by == Who::Check && m.read == 5
    ));
}

#[test]
fn first_sight_ignores_ended_prs_and_picks_initial_state() {
    let mut merged = mine();
    merged.merged = true;
    assert_eq!(PicturesRule::first_sight(&merged), None);

    let mut pending = mine();
    pending.checks.pending = 1;
    assert_eq!(
        PicturesRule::first_sight(&pending),
        Some(FirstSight {
            event: PrEvent::ChecksRunning,
            to: Pr::ChecksRunning,
        })
    );
}

#[test]
fn first_sight_calls_only_your_own_pr_ready_to_merge_and_waits_on_approval_for_yours() {
    let mut theirs = approved(mine());
    theirs.mine = false;
    theirs.reviewed_now = Some(false);
    theirs.pass.coming = false;
    assert!(theirs.ready_to_merge());
    let first = PicturesRule::first_sight(&theirs).unwrap();
    assert_eq!(
        (first.event, first.to),
        (PrEvent::SeenOpen, Pr::WaitsForApproval)
    );

    let mut yours = mine();
    yours.reviewed_now = Some(false);
    assert!(!yours.ready_to_merge());
    let first = PicturesRule::first_sight(&yours).unwrap();
    assert_eq!(
        (first.event, first.to),
        (PrEvent::SeenReviewed, Pr::WaitsForApproval)
    );
}

#[test]
fn a_pr_whose_state_has_ended_is_not_moved_again_by_its_merge() {
    let table = table();
    let mut merged = mine();
    merged.merged = true;
    let verdict = PicturesRule::decide_settle(&PictureSnap {
        key: "o#1",
        state: Pr::Merged,
        state_ended: true,
        version: 6,
        picture: &merged,
        held_asked: None,
        table: &table,
    });
    assert_eq!(verdict.decision.changes, Vec::new());
    assert_eq!(verdict.decision.actions, Vec::new());
}

#[test]
fn a_draft_that_left_draft_moves_to_where_a_new_pr_would_start() {
    let table = table();
    let settle = |picture: &Picture| {
        PicturesRule::decide_settle(&PictureSnap {
            key: "o#1",
            state: Pr::Draft,
            state_ended: false,
            version: 2,
            picture,
            held_asked: None,
            table: &table,
        })
        .decision
        .actions
    };
    let mut unreviewed = mine();
    unreviewed.reviewed_now = Some(false);
    assert_eq!(
        settle(&unreviewed),
        vec![
            PictureAction::Entered(Pr::InReview),
            PictureAction::TakeWaiting
        ]
    );

    let mut pending = mine();
    pending.reviewed_now = Some(true);
    pending.checks.pending = 1;
    assert_eq!(
        settle(&pending),
        vec![
            PictureAction::Entered(Pr::ChecksRunning),
            PictureAction::TakeWaiting
        ]
    );
}

#[test]
fn a_closed_pr_seen_open_again_reopens_in_review_and_clears_no_held_note() {
    let table = table();
    let mut reopened = mine();
    reopened.reviewed_now = Some(false);
    let verdict = PicturesRule::decide_settle(&PictureSnap {
        key: "o#1",
        state: Pr::Closed,
        state_ended: false,
        version: 7,
        picture: &reopened,
        held_asked: None,
        table: &table,
    });
    assert_eq!(
        verdict.decision.actions,
        vec![
            PictureAction::Entered(Pr::InReview),
            PictureAction::TakeWaiting
        ]
    );
    let [Change::Move(moved)] = verdict.decision.changes.as_slice() else {
        panic!("{:?}", verdict.decision.changes);
    };
    assert_eq!(
        moved.why,
        format!(
            "{} read in the picture",
            PrEvent::entering(Pr::InReview).as_str()
        )
    );
    assert_eq!(moved.read, 7);
}

#[test]
fn a_pr_leaving_draft_waits_in_review_or_on_approval_and_only_yours_held_is_ready_to_merge() {
    let mut theirs = approved(mine());
    theirs.mine = false;
    theirs.reviewed_now = Some(false);
    theirs.pass.coming = false;
    theirs.merge_flags.hold = true;
    assert!(theirs.ready_to_merge());
    assert_eq!(PicturesRule::left_draft(&theirs), Pr::WaitsForApproval);

    let mut yours_ready = approved(mine());
    yours_ready.reviewed_now = Some(true);
    assert!(yours_ready.ready_to_merge());
    assert_eq!(PicturesRule::left_draft(&yours_ready), Pr::WaitsForApproval);
    yours_ready.merge_flags.hold = true;
    assert_eq!(PicturesRule::left_draft(&yours_ready), Pr::ReadyToMerge);
}
