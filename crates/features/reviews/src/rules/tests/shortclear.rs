use prw_store::decision::Change;

use super::*;

#[test]
fn clear_note_and_hide_refused_idempotency() {
    assert!(ShortClearRule::should_clear(false, false, true));
    assert!(!ShortClearRule::should_clear(false, false, false));

    let ids = ShortClearRule::collect_ids(
        Some("7001"),
        &[
            KeptComment {
                id: "7001",
                marker: "m",
            },
            KeptComment {
                id: "7002",
                marker: "m",
            },
            KeptComment {
                id: "7003",
                marker: "other",
            },
        ],
        "m",
    );
    assert_eq!(ids, vec!["7001", "7002"]);

    assert_eq!(
        ShortClearRule::decide_clear_note("short-comment", "conflict/o#1", true, false).changes,
        Vec::new()
    );
    let cleared = ShortClearRule::decide_clear_note("short-comment", "conflict/o#1", true, true);
    assert_eq!(
        cleared.changes,
        vec![Change::Clear {
            kind: "short-comment",
            key: "conflict/o#1".into(),
        }]
    );

    let (dec, why) =
        ShortClearRule::decide_hide_refused_report("o#1", Some("timeout"), 42, None).unwrap();
    assert_eq!(why, "timeout");
    assert_eq!(
        dec.changes,
        vec![Change::NoteText {
            kind: HIDE_REFUSED_SEEN,
            key: "o#1".into(),
            value: "42".into(),
        }]
    );
    assert!(
        ShortClearRule::decide_hide_refused_report("o#1", Some("timeout"), 42, Some("42"))
            .is_none()
    );
}

#[test]
fn a_pr_merged_closed_or_gone_each_clears_alone() {
    assert!(!ShortClearRule::should_clear(false, false, false));
    assert!(ShortClearRule::should_clear(true, false, false));
    assert!(ShortClearRule::should_clear(false, true, false));
    assert!(ShortClearRule::should_clear(false, false, true));
}
