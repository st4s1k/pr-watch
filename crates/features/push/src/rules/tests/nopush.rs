use prw_store::decision::Change;

use super::*;

fn snap() -> NoPushSnap {
    NoPushSnap {
        key: "orders#167".into(),
        job: "fix-orders#167-1".into(),
        folder_display: "checkouts".into(),
        edited: false,
        has_repo: true,
        fixed: Vec::new(),
        written: Vec::new(),
    }
}

#[test]
fn outside_fix_and_unchanged_reply_advance_and_clear_tracking() {
    let mut s = snap();
    s.fixed.push(FixedItemSnap {
        id: "f1".into(),
        version: 2,
        in_pushed_head: true,
        outside_repo: true,
    });
    s.written.push(ReplyChangeSnap {
        id: 11,
        thread: "t-1".into(),
        version: 1,
        speaks_of_change: false,
    });
    let decision = NoPushRule::decide(&s).unwrap();
    assert_eq!(decision.changes.len(), 6);
    assert!(matches!(decision.changes[0], Change::MoveSession(..)));
    assert!(matches!(
        decision.changes[2],
        Change::Clear {
            kind: "privreviewed",
            ..
        }
    ));
    assert!(matches!(
        decision.changes[3],
        Change::Clear {
            kind: "privreviewed-on",
            ..
        }
    ));
    assert!(matches!(
        decision.changes[4],
        Change::Clear {
            kind: PASS_ENDED,
            ..
        }
    ));
    assert_eq!(
        decision.actions,
        vec![
            NoPushAction::PostDue,
            NoPushAction::DonePr {
                job: "fix-orders#167-1".into()
            }
        ]
    );
}

#[test]
fn in_repo_fix_or_reply_speaking_of_change_is_refused() {
    let mut in_repo = snap();
    in_repo.fixed.push(FixedItemSnap {
        id: "f2".into(),
        version: 1,
        in_pushed_head: false,
        outside_repo: false,
    });
    let err = NoPushRule::decide(&in_repo).unwrap_err().line;
    assert!(err.contains("nothing is staged"), "{err}");

    let mut speaks = snap();
    speaks.written.push(ReplyChangeSnap {
        id: 1,
        thread: "t-1".into(),
        version: 1,
        speaks_of_change: true,
    });
    let err = NoPushRule::decide(&speaks).unwrap_err().line;
    assert!(err.contains("speaks of a change"), "{err}");
    assert!(err.contains("t-1"), "{err}");
}

#[test]
fn unchanged_word_speaks_of_no_change() {
    assert!(!NoPushRule::speaks_of_change(Some("not changed: test")));
    assert!(!NoPushRule::speaks_of_change(Some("your call: pick")));
    assert!(NoPushRule::speaks_of_change(Some("fixed: renamed")));
    assert!(NoPushRule::speaks_of_change(None));
}

#[test]
fn a_fix_already_pushed_moves_to_pushed_at_the_version_its_stage_left() {
    let mut s = snap();
    s.fixed.push(FixedItemSnap {
        id: "f1".into(),
        version: 2,
        in_pushed_head: true,
        outside_repo: false,
    });
    let decision = NoPushRule::decide(&s).unwrap();
    let Change::MoveSession(stage, _) = &decision.changes[0] else {
        panic!("{:?}", decision.changes[0]);
    };
    assert_eq!(stage.read, 2);
    let Change::Move(push) = &decision.changes[1] else {
        panic!("{:?}", decision.changes[1]);
    };
    assert_eq!(push.event, ItemEvent::Push.word());
    assert_eq!(push.read, 3);
}
