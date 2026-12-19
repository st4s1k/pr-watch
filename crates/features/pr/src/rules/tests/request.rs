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
