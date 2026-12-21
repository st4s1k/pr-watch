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
