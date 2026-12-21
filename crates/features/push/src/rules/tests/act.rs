use prw_store::decision::Change;

use super::*;

#[test]
fn claim_transitions_written_and_due_notes_and_skips_already_posted() {
    let written = ActRule::decide_note_claim(&NoteClaimSnap {
        key: "o#1".into(),
        text: Some("1. Note".into()),
        state: Some(Say::Written),
        version: 1,
    });
    assert_eq!(written.changes.len(), 2);

    let due = ActRule::decide_note_claim(&NoteClaimSnap {
        key: "o#1".into(),
        text: Some("1. Note".into()),
        state: Some(Say::Due),
        version: 2,
    });
    assert_eq!(due.changes.len(), 1);

    let posted = ActRule::decide_note_claim(&NoteClaimSnap {
        key: "o#1".into(),
        text: Some("1. Note".into()),
        state: Some(Say::Posted),
        version: 3,
    });
    assert_eq!(posted.changes, Vec::new());
}

#[test]
fn settle_clears_push_note_only_when_posted_text_matches() {
    let cleared = ActRule::decide_note_settle("o#1", 3, SayEvent::Done, "posted", true, true);
    assert!(matches!(
        cleared.changes[1],
        Change::Clear {
            kind: PUSH_NOTE,
            ..
        }
    ));
    assert_eq!(cleared.actions, Vec::<bool>::new());

    let rewritten = ActRule::decide_note_settle("o#1", 3, SayEvent::Done, "posted", true, false);
    assert_eq!(rewritten.changes.len(), 1);
    assert_eq!(rewritten.actions, vec![true]);
}

#[test]
fn removable_worktree_requires_ended_pr_idle_and_not_running() {
    assert!(ActRule::removable_worktree(&WorktreeSnap {
        pr_open: Some(false),
        in_use: false,
        running: false,
    }));
    assert!(!ActRule::removable_worktree(&WorktreeSnap {
        pr_open: Some(true),
        in_use: false,
        running: false,
    }));
    assert!(!ActRule::removable_worktree(&WorktreeSnap {
        pr_open: Some(false),
        in_use: true,
        running: false,
    }));
    assert!(!ActRule::removable_worktree(&WorktreeSnap {
        pr_open: Some(false),
        in_use: false,
        running: true,
    }));
}

#[test]
fn a_written_note_with_no_text_is_never_claimed() {
    let empty = ActRule::decide_note_claim(&NoteClaimSnap {
        key: "o#1".into(),
        text: None,
        state: Some(Say::Written),
        version: 1,
    });
    assert_eq!(empty.changes, Vec::new());
}
