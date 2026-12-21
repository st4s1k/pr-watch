use prw_store::decision::Change;

use super::*;

fn sha(s: &str) -> CommitSha {
    s.parse().unwrap()
}

fn read_snap(
    relation: OriginRelation,
    flags: WorkFlags,
    items: Vec<LocalItemSnap>,
) -> ReadAt<StageSnap> {
    ReadAt::of(
        Some(sha("aaaa111")),
        4,
        StageSnap {
            key: "orders#167".into(),
            job: "fix-orders#167-1".into(),
            folder: "orders".into(),
            note: Some("Fixed the helper.".into()),
            note_say_version: 0,
            note_say_needs_write: true,
            local_head: sha("dddd444"),
            origin_branch: "PRJ-1-work".into(),
            relation,
            flags,
            review_requested: true,
            has_staged_finding: false,
            local_items: items,
        },
    )
    .unwrap()
}

#[test]
fn rebased_branch_stages_with_origin_read_head_and_diverged_refuses() {
    let rebased = read_snap(
        OriginRelation::Rebased,
        WorkFlags {
            git_staged: true,
            reword_kept: false,
        },
        vec![LocalItemSnap {
            id: "f1".into(),
            version: 2,
            is_finding: true,
        }],
    );
    let decision = FixesRule::decide_stage(&rebased, "fixes_staged").unwrap();
    assert_eq!(decision.changes.len(), 6);
    assert!(matches!(
        &decision.changes[0],
        Change::PutStaged { staged, .. }
            if staged.head.as_ref().map(CommitSha::as_str) == Some("dddd444")
                && staged.read.as_ref().map(CommitSha::as_str) == Some("aaaa111")
    ));
    assert!(matches!(
        decision.changes[1],
        Change::Clear {
            kind: READ_TREE,
            ..
        }
    ));
    assert!(matches!(
        decision.changes[2],
        Change::NoteText {
            kind: PUSH_NOTE,
            ..
        }
    ));
    assert!(matches!(decision.changes[3], Change::Move(_)));
    assert!(matches!(decision.changes[4], Change::MoveSession(..)));
    assert!(matches!(
        decision.changes[5],
        Change::NoteText {
            kind: STAGED_UNREAD,
            ..
        }
    ));
    assert_eq!(
        decision.actions,
        vec![StageAction::DonePr {
            word: "fixes_staged",
            job: "fix-orders#167-1".into(),
        }]
    );

    let diverged = read_snap(
        OriginRelation::Diverged,
        WorkFlags {
            git_staged: true,
            reword_kept: false,
        },
        Vec::new(),
    );
    let err = FixesRule::decide_stage(&diverged, "fixes_staged")
        .unwrap_err()
        .line;
    assert!(
        err.contains("your branch and origin have diverged"),
        "{err}"
    );
    assert!(err.contains("origin/PRJ-1-work"), "{err}");
}

#[test]
fn reword_kept_stages_even_without_git_changes_and_empty_runs_nopush() {
    let mut snap = read_snap(
        OriginRelation::SameHead,
        WorkFlags {
            git_staged: false,
            reword_kept: true,
        },
        Vec::new(),
    );
    snap.value.note_say_needs_write = false;
    let decision = FixesRule::decide_stage(&snap, "fixes_staged").unwrap();
    assert!(matches!(decision.changes[0], Change::PutStaged { .. }));
    assert!(decision
        .changes
        .iter()
        .all(|c| !matches!(c, Change::Move(_))));

    let empty = read_snap(
        OriginRelation::SameHead,
        WorkFlags {
            git_staged: false,
            reword_kept: false,
        },
        Vec::new(),
    );
    let decision = FixesRule::decide_stage(&empty, "fixes_staged").unwrap();
    assert_eq!(decision.changes, Vec::new());
    assert_eq!(decision.actions, vec![StageAction::RunNoPush]);
}

#[test]
fn ends_word_picks_stage_word_by_job_kind() {
    assert_eq!(
        FixesRule::ends_word("fix-o#1-1", false),
        Some("fixes_staged")
    );
    assert_eq!(FixesRule::ends_word("build-1", false), Some("fixes_staged"));
    assert_eq!(FixesRule::ends_word("check-1", false), Some("fix_staged"));
    assert_eq!(FixesRule::ends_word("conflict-1", true), Some("solved"));
    assert_eq!(FixesRule::ends_word("conflict-1", false), None);
    assert_eq!(FixesRule::ends_word("review-1", false), None);
}

#[test]
fn a_staged_finding_is_marked_unread_only_when_a_review_was_requested() {
    let finding = || {
        vec![LocalItemSnap {
            id: "f1".into(),
            version: 2,
            is_finding: true,
        }]
    };
    let flags = WorkFlags {
        git_staged: true,
        reword_kept: false,
    };
    let mut unasked = read_snap(OriginRelation::SameHead, flags, finding());
    unasked.value.review_requested = false;
    let decision = FixesRule::decide_stage(&unasked, "fixes_staged").unwrap();
    assert!(decision.changes.contains(&Change::Clear {
        kind: STAGED_UNREAD,
        key: "orders#167".into(),
    }));
    assert!(!decision.changes.iter().any(|change| matches!(
        change,
        Change::NoteText {
            kind: STAGED_UNREAD,
            ..
        }
    )));
}
