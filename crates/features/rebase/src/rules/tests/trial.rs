use prw_pr::compare::KeptCompare;
use prw_pr::engine::REBASED_SAME;
use prw_pr::picture::Picture;
use prw_store::decision::Change;

use crate::rules::trial::{
    ApprovedCompareSnap, ApprovedRule, CloneChecks, TrialLookVerdict, TrialRule, REBASED_CHANGED,
};

#[test]
fn clone_requirements_and_picture_fill() {
    assert!(TrialRule::clone_has_all(
        &CloneChecks {
            clone_exists: true,
            has_main_sha: true,
            all_missing_empty: true,
        },
        true
    ));
    assert!(!TrialRule::clone_has_all(
        &CloneChecks {
            clone_exists: true,
            has_main_sha: true,
            all_missing_empty: false,
        },
        true
    ));
    assert!(!TrialRule::clone_has_all(
        &CloneChecks {
            clone_exists: true,
            has_main_sha: false,
            all_missing_empty: true,
        },
        true
    ));
    assert!(!TrialRule::clone_has_all(
        &CloneChecks {
            clone_exists: true,
            has_main_sha: true,
            all_missing_empty: true,
        },
        false
    ));
    assert!(TrialRule::stopped_at(true, Some("aaaa111"), "aaaa111"));
    assert!(!TrialRule::stopped_at(true, Some("aaaa111"), "bbbb222"));
    assert!(TrialRule::has_leftovers_block(false, false, true));
    assert!(!TrialRule::has_leftovers_block(false, true, true));
    assert!(!TrialRule::has_leftovers_block(true, false, true));

    let mut picture = Picture::default();
    TrialRule::fill_picture(
        &mut picture,
        &Ok(Some(TrialLookVerdict {
            behind: true,
            conflicts: false,
            tip: Some("1111111".parse().unwrap()),
            behind_by: 3,
            forked: Some("2222222".parse().unwrap()),
        })),
        true,
    );
    assert!(picture.main_diff.behind_main);
    assert!(picture.main_diff.conflicts);
    assert!(!picture.merge_facts.not_compared);
    assert_eq!(picture.behind_by, 3);
    assert_eq!(
        picture.tip.as_ref().map(prw_types::CommitSha::as_str),
        Some("1111111")
    );

    TrialRule::fill_picture(&mut picture, &Err("git failed".into()), false);
    assert!(picture.merge_facts.not_compared);

    TrialRule::fill_picture(
        &mut picture,
        &Ok(Some(TrialLookVerdict {
            behind: false,
            conflicts: true,
            tip: None,
            behind_by: 0,
            forked: None,
        })),
        false,
    );
    assert!(!picture.merge_facts.not_compared);
    assert!(picture.main_diff.conflicts);
}

fn not_compared_after_a_failed_look(behind: u32, picture_tip: Option<&str>) -> bool {
    let compare = KeptCompare {
        tip: "aaaa111122223333444455556666777788889999".parse().unwrap(),
        head: "bbbb111122223333444455556666777788889999".parse().unwrap(),
        into: "main".into(),
        behind,
        base: "cccc111122223333444455556666777788889999".parse().unwrap(),
    };
    let mut picture = Picture::default();
    compare.put_on(&mut picture);
    picture.tip = picture_tip.map(|tip| tip.parse().unwrap());
    TrialRule::fill_picture(&mut picture, &Err("offline".into()), false);
    picture.merge_facts.not_compared
}

#[test]
fn a_failed_look_leaves_a_pr_compared_only_when_it_is_level_with_the_tip_it_was_compared_with() {
    assert!(!not_compared_after_a_failed_look(0, Some("aaaa111")));
    assert!(not_compared_after_a_failed_look(0, Some("dddd111")));
    assert!(not_compared_after_a_failed_look(0, None));
    assert!(not_compared_after_a_failed_look(2, Some("aaaa111")));
}

#[test]
fn approved_note_and_unchecked_candidates() {
    let mut pic = Picture {
        key: "orders#3".into(),
        mine: true,
        base: "main".into(),
        main: "main".into(),
        ..Picture::default()
    };
    pic.merge_facts.review_decision = "APPROVED".into();
    assert!(ApprovedRule::should_compare(&pic));
    pic.merge_facts.review_decision = "REVIEW_REQUIRED".into();
    assert!(!ApprovedRule::should_compare(&pic));

    let at_head = ApprovedCompareSnap {
        head_str: "bbbb222".into(),
        same_heads: String::new(),
        changed_heads: String::new(),
        candidate_heads: vec!["bbbb222".into()],
    };
    assert_eq!(ApprovedRule::next_unchecked(&at_head), Vec::<&str>::new());

    let snap = ApprovedCompareSnap {
        head_str: "cccc333".into(),
        same_heads: "0000111".into(),
        changed_heads: "aaaa111".into(),
        candidate_heads: vec!["aaaa111".into(), "bbbb222".into()],
    };
    assert_eq!(ApprovedRule::next_unchecked(&snap), vec!["bbbb222"]);

    let retry = ApprovedRule::decide_approved_note(
        "orders#3",
        "cccc333",
        "0000111",
        "aaaa111",
        &[("bbbb222".into(), None)],
    );
    assert_eq!(retry.changes, Vec::new());

    let already_same = ApprovedCompareSnap {
        same_heads: "bbbb222".into(),
        ..snap
    };
    assert_eq!(
        ApprovedRule::next_unchecked(&already_same),
        Vec::<&str>::new()
    );

    let same_dec = ApprovedRule::decide_approved_note(
        "orders#3",
        "cccc333",
        "0000111",
        "aaaa111",
        &[("bbbb222".into(), Some(true))],
    );
    assert_eq!(
        same_dec.changes,
        vec![Change::NoteText {
            kind: REBASED_SAME,
            key: "orders#3/cccc333".into(),
            value: "0000111 bbbb222".into(),
        }]
    );

    let changed_dec = ApprovedRule::decide_approved_note(
        "orders#3",
        "cccc333",
        "0000111",
        "aaaa111",
        &[("bbbb222".into(), Some(false))],
    );
    assert_eq!(
        changed_dec.changes,
        vec![Change::NoteText {
            kind: REBASED_CHANGED,
            key: "orders#3/cccc333".into(),
            value: "aaaa111 bbbb222".into(),
        }]
    );

    assert_eq!(
        ApprovedRule::decide_approved_note(
            "orders#3",
            "cccc333",
            "0000111 bbbb222",
            "aaaa111 bbbb222",
            &[("bbbb222".into(), Some(true))],
        )
        .changes,
        Vec::new()
    );
    assert_eq!(
        ApprovedRule::decide_approved_note(
            "orders#3",
            "cccc333",
            "0000111",
            "aaaa111 bbbb222",
            &[("bbbb222".into(), Some(false))],
        )
        .changes,
        Vec::new()
    );

    let spans = ApprovedRule::span_pair("m1", "h1", "m2", "h2");
    assert_eq!(spans.before.head, "h1");
    assert_eq!(spans.now.base, "m2");
}

#[test]
fn an_approved_pr_that_merged_or_closed_is_never_compared() {
    let open = || {
        let mut pic = Picture {
            key: "orders#3".into(),
            mine: true,
            base: "main".into(),
            main: "main".into(),
            ..Picture::default()
        };
        pic.merge_facts.review_decision = "APPROVED".into();
        pic
    };
    let mut merged = open();
    merged.merged = true;
    assert!(!ApprovedRule::should_compare(&merged));
    let mut closed = open();
    closed.closed = true;
    assert!(!ApprovedRule::should_compare(&closed));
}
