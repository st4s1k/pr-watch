use prw_store::decision::Change;
use prw_store::keep::Done;

use super::*;
use crate::picture::tests::mine;
use crate::pr::table;

#[test]
fn stop_pins_version_and_writes_stopped_from_plain_text_note() {
    let table = table();
    let decision = RequestRule::stop(&StopSnap {
        key: "o#1",
        state: Pr::Fixing,
        gate_resume: None,
        version: 7,
        table: &table,
    })
    .unwrap();
    assert!(matches!(
        decision.changes[0],
        Change::NoteText { kind: STOPPED_FROM, ref value, .. } if value == "fixing"
    ));
    assert!(matches!(
        decision.changes[1],
        Change::Move(ref m) if m.read == 7 && m.by == Who::You
    ));

    let gated = RequestRule::stop(&StopSnap {
        key: "o#1",
        state: Pr::WaitingForGate,
        gate_resume: Some(Pr::CheckFailing),
        version: 9,
        table: &table,
    })
    .unwrap();
    assert!(matches!(
        gated.changes[0],
        Change::NoteText { kind: STOPPED_FROM, ref value, .. } if value == "check_failing"
    ));
    assert!(matches!(
        gated.changes[1],
        Change::Move(ref m) if m.read == 9 && m.by == Who::You
    ));
}

#[test]
fn done_because_never_moves_twice_and_handles_wrong_job() {
    let table = table();
    let pic = mine();
    let already = RequestRule::done_because(&DoneSnap {
        key: "o#1",
        state: Pr::Fixing,
        state_word: "Fixing",
        kept_job: "fix-o#1-2",
        version: 2,
        word: "fixes_staged",
        job: "fix-o#1-2",
        because: None,
        done_state: Done::Taken,
        picture: &pic,
        now: 100,
        table: &table,
    })
    .unwrap();
    assert!(matches!(already, DoneVerdict::AlreadyDone(_)));

    let waiting = RequestRule::done_because(&DoneSnap {
        key: "o#1",
        state: Pr::InReview,
        state_word: "In review",
        kept_job: "review-o#1-1",
        version: 1,
        word: "fixes_staged",
        job: "fix-o#1-2",
        because: None,
        done_state: Done::New,
        picture: &pic,
        now: 100,
        table: &table,
    })
    .unwrap();
    assert!(matches!(waiting, DoneVerdict::KeptWaiting(ref a) if a.kept));
}

#[test]
fn push_now_returns_start_job_when_already_pushing() {
    let table = table();
    let (to, decision) = RequestRule::push_now(&PushNowSnap {
        key: "o#1",
        state: Pr::Pushing,
        job: "push-o#1-3",
        version: 3,
        why: "push",
        table: &table,
    });
    assert_eq!(to, None);
    assert_eq!(decision.changes, Vec::new());
    assert!(matches!(
        decision.actions[0],
        RequestAction::StartJob(ref s) if s.job == "push-o#1-3"
    ));
}

fn settled_call<'a>(
    state: Pr,
    why: &'a str,
    picture: &'a Picture,
    table: &'a TableDef,
) -> Decision<RequestAction> {
    RequestRule::leave_a_settled_call(&SettledCallSnap {
        key: "o#1",
        state,
        why,
        version: 4,
        picture,
        table,
    })
}

#[test]
fn a_your_call_whose_handed_change_is_done_moves_on_to_what_the_picture_shows() {
    let table = table();
    let waiting = Picture {
        key: "o#1".into(),
        ..Picture::default()
    };
    assert_eq!(Fact::first(&waiting), Fact::WaitsForApproval);
    let left = settled_call(Pr::YourCall, "the change you asked for", &waiting, &table);
    assert_eq!(
        left.actions,
        vec![RequestAction::Entered(Pr::WaitsForApproval)]
    );
    assert!(matches!(
        left.changes.as_slice(),
        [Change::Move(m)] if m.by == Who::App && m.read == 4
    ));
}

#[test]
fn a_your_call_stays_for_a_check_or_conflict_call_unsaved_work_an_open_fact_or_a_call() {
    let table = table();
    let waiting = Picture {
        key: "o#1".into(),
        ..Picture::default()
    };
    let unsaved = format!("{}: src/lib.rs", checkouts::UNSAVED);
    for (state, why) in [
        (Pr::Fixing, "the change you asked for"),
        (Pr::YourCall, "check-o#1-1 failed twice"),
        (Pr::YourCall, "conflict-o#1-1 could not solve it"),
        (Pr::YourCall, unsaved.as_str()),
    ] {
        assert_eq!(
            settled_call(state, why, &waiting, &table),
            Decision::default(),
            "{why}"
        );
    }

    let mut conflicts = mine();
    conflicts.main_diff.conflicts = true;
    assert_eq!(Fact::first(&conflicts), Fact::Conflicts);
    assert_eq!(
        settled_call(Pr::YourCall, "the change you asked for", &conflicts, &table),
        Decision::default()
    );

    let called = Picture {
        called_for: Some(Fact::WaitsForApproval),
        ..waiting
    };
    assert_eq!(
        settled_call(Pr::YourCall, "the change you asked for", &called, &table),
        Decision::default()
    );
}

#[test]
fn a_held_pr_released_moves_to_in_review_and_clears_its_held_note() {
    let table = table();
    let release = |state: Pr| {
        RequestRule::release_held(&ReleaseHeldSnap {
            key: "o#1",
            state,
            version: 3,
            who: Who::You,
            why: "released by you",
            table: &table,
        })
    };
    let released = release(Pr::Held).unwrap();
    assert_eq!(released.actions, vec![RequestAction::Entered(Pr::InReview)]);
    assert!(matches!(
        released.changes.as_slice(),
        [Change::Clear { kind: HELD_ASKED, .. }, Change::Move(m)] if m.read == 3
    ));
    assert_eq!(release(Pr::InReview), None);
}

#[test]
fn push_now_moves_to_pushing_from_staged_and_from_another_jobs_push() {
    let table = table();
    let press = |state: Pr, job: &str| {
        RequestRule::push_now(&PushNowSnap {
            key: "o#1",
            state,
            job,
            version: 3,
            why: "push",
            table: &table,
        })
    };
    for (state, job) in [(Pr::Staged, "push-o#1-3"), (Pr::Pushing, "fix-o#1-3")] {
        let (to, decision) = press(state, job);
        assert_eq!(to, Some(Pr::Pushing), "{job}");
        assert_eq!(decision.actions, vec![RequestAction::Entered(Pr::Pushing)]);
    }
}

#[test]
fn mark_ready_moves_only_a_draft_to_where_it_leaves_draft() {
    let table = table();
    let mut picture = mine();
    picture.reviewed_now = Some(false);
    let mark = |state: Pr| {
        RequestRule::mark_ready(&MarkReadySnap {
            key: "o#1",
            state,
            version: 2,
            picture: &picture,
            why: "ready by you",
            table: &table,
        })
    };
    let (to, decision) = mark(Pr::Draft).unwrap();
    assert_eq!(to, Pr::InReview);
    assert_eq!(decision.actions, vec![RequestAction::Entered(Pr::InReview)]);
    assert!(mark(Pr::InReview).is_none());
}

#[test]
fn a_merge_job_that_merged_moves_to_merged_as_the_app_not_the_check() {
    let table = table();
    let pic = mine();
    let done = RequestRule::done_because(&DoneSnap {
        key: "o#1",
        state: Pr::Merging,
        state_word: "Merging",
        kept_job: "merge-o#1-1",
        version: 5,
        word: crate::outcome::Outcome::Merged.word(),
        job: "merge-o#1-1",
        because: None,
        done_state: Done::New,
        picture: &pic,
        now: 100,
        table: &table,
    })
    .unwrap();
    let DoneVerdict::Move { to, decision } = done else {
        panic!("{done:?}");
    };
    assert_eq!(to, Pr::Merged);
    assert!(matches!(
        decision.changes.as_slice(),
        [Change::Move(m)] if m.by == Who::App && m.read == 5
    ));
}

#[test]
fn a_change_asked_while_the_owner_works_is_kept_and_waits_for_its_done() {
    let table = table();
    let pic = mine();
    let (to, decision) = RequestRule::ask_change(&AskChangeSnap {
        key: "o#1",
        state: Pr::Fixing,
        state_word: "Fixing",
        version: 2,
        picture: &pic,
        why: "rename the helper",
        now: 100,
        table: &table,
    })
    .unwrap();
    assert_eq!(to, None);
    assert_eq!(decision.changes, Vec::new());
    assert_eq!(
        decision.actions,
        vec![
            RequestAction::PutChange {
                key: "o#1".into(),
                why: "rename the helper".into(),
                now: 100,
            },
            RequestAction::SayWhy("waits for the owner's done".into()),
        ]
    );
}

#[test]
fn move_to_quiet_refuses_your_own_pr_and_holds_a_teammates_pr() {
    let table = table();
    let own = mine();
    let refused = RequestRule::move_to_quiet(&QuietSnap {
        key: "o#1",
        state: Pr::InReview,
        version: 2,
        picture: &own,
        table: &table,
    })
    .unwrap_err();
    assert_eq!(
        refused.line,
        "your own PR does not move to Not reviewed by hand"
    );

    let mut teammate = Picture {
        key: "o#1".into(),
        ..Picture::default()
    };
    teammate.flags.review_requested = true;
    let (to, decision) = RequestRule::move_to_quiet(&QuietSnap {
        key: "o#1",
        state: Pr::InReview,
        version: 4,
        picture: &teammate,
        table: &table,
    })
    .unwrap();
    assert_eq!(to, Some(Pr::Held));
    assert_eq!(decision.actions, vec![RequestAction::Entered(Pr::Held)]);
    assert!(matches!(
        decision.changes.as_slice(),
        [
            Change::NoteText { kind: HELD_ASKED, value, .. },
            Change::Move(m)
        ] if value == "1" && m.by == Who::You && m.read == 4
    ));

    let (again, idle) = RequestRule::move_to_quiet(&QuietSnap {
        key: "o#1",
        state: Pr::Held,
        version: 5,
        picture: &teammate,
        table: &table,
    })
    .unwrap();
    assert_eq!(again, None);
    assert_eq!(idle, Decision::default());
}
