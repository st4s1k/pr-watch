use prw_pr::readat::ReadAt;
use prw_store::decision::Change;

use super::*;

#[test]
fn started_and_finish_cleanup_and_review_over_rules() {
    let read = ReadAt::of(
        "abcd1234".parse().ok(),
        1,
        PassStartSnap {
            session_id: "s1".into(),
            resolved_ids: vec!["t1".into()],
            by_hand: ByHand::First,
            known_at: 1000,
        },
    )
    .unwrap();
    let d1 = PassRule::decide_started(&read, "orders#1");
    let d2 = PassRule::decide_started(&read, "orders#1");
    assert_eq!(d1.changes, d2.changes);
    assert_eq!(d1.changes.len(), 5);

    let without_head = PassRule::decide_started_without_head(
        &PassStartSnap {
            session_id: "s1".into(),
            resolved_ids: Vec::new(),
            by_hand: ByHand::No,
            known_at: 1000,
        },
        "orders#1",
    );
    assert_eq!(without_head.changes.len(), 5);
    assert!(matches!(
        &without_head.changes[1],
        Change::NoteText {
            kind: READ_NOTE,
            value,
            ..
        } if value.is_empty()
    ));
    assert!(matches!(
        &without_head.changes[3],
        Change::Clear {
            kind: RESUME_NOTE,
            ..
        }
    ));
    assert!(matches!(
        &without_head.changes[4],
        Change::Clear { kind: BY_HAND, .. }
    ));

    let short_clean = PassRule::decide_finish_cleanup("orders#1", true, Some("abcd1234"));
    assert_eq!(short_clean.actions, vec![true]);
    assert_eq!(
        short_clean.changes,
        vec![Change::Clear {
            kind: PASS_SHORT,
            key: "orders#1".into(),
        }]
    );

    let full_clean = PassRule::decide_finish_cleanup("orders#1", false, Some("abcd1234"));
    assert_eq!(full_clean.actions, vec![false]);
    assert_eq!(full_clean.changes.len(), 3);

    assert_eq!(
        PassRule::review_over_word(true, "review-s1", false, 2),
        Some("findings")
    );
    assert_eq!(
        PassRule::review_over_word(true, "review-s1", false, 0),
        Some("nothing")
    );
    assert_eq!(PassRule::review_over_word(true, "review-s1", true, 1), None);
    assert_eq!(
        PassRule::review_over_word(false, "review-s1", false, 1),
        None
    );
}

#[test]
fn how_a_pass_was_asked_reads_back_from_its_note() {
    for by_hand in [ByHand::No, ByHand::First, ByHand::Whole] {
        assert_eq!(ByHand::of_note(by_hand.note()), by_hand);
    }
    assert_eq!(ByHand::of_note(Some("1")), ByHand::First);
}
