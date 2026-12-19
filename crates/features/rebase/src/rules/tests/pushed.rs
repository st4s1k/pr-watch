use prw_pr::engine::REBASED_SAME;
use prw_pr::readat::ReadAt;
use prw_store::decision::Change;

use crate::rules::pushed::{PushedRule, PushedSnap};

#[test]
fn same_as_before_records_head_under_new_head_only_when_equal() {
    let read_same = ReadAt::of(
        "aaaa111".parse().ok(),
        2,
        PushedSnap {
            key: "orders#5".into(),
            before_same: Some("0000111".into()),
            new_head: "bbbb222".into(),
            same: Some(true),
        },
    )
    .unwrap();

    let first = PushedRule::same_as_before_decision(&read_same);
    let second = PushedRule::same_as_before_decision(&read_same);
    assert_eq!(first.changes, second.changes);
    assert_eq!(
        first.changes,
        vec![Change::NoteText {
            kind: REBASED_SAME,
            key: "orders#5/bbbb222".into(),
            value: "0000111 aaaa111".into(),
        }]
    );

    let read_changed = ReadAt::of(
        "aaaa111".parse().ok(),
        2,
        PushedSnap {
            same: Some(false),
            ..read_same.value
        },
    )
    .unwrap();
    assert_eq!(
        PushedRule::same_as_before_decision(&read_changed).changes,
        Vec::new()
    );
}
