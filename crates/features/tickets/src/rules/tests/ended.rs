use super::*;

const KEY: &str = "PRJ-7";

fn ending(restarted: Option<bool>, noted: bool) -> Ending<'static> {
    Ending {
        key: KEY,
        restarted,
        noted,
        again: true,
        parked: false,
        failed_at: None,
        now: 1000,
    }
}

#[test]
fn a_first_end_starts_the_session_again() {
    assert_eq!(
        ending(Some(false), false).decide(),
        Decision {
            changes: Vec::new(),
            actions: vec![Action::StartSession {
                key: KEY.into(),
                start: Start::Again,
            }],
        }
    );
}

#[test]
fn a_first_end_waits_when_plan_by_itself_is_off() {
    let mut off = ending(Some(false), false);
    off.again = false;
    assert_eq!(off.decide(), Decision::default());
}

#[test]
fn a_session_the_watch_closed_is_not_started_again_by_the_check() {
    let mut parked = ending(Some(false), false);
    parked.parked = true;
    assert_eq!(parked.decide(), Decision::default());
}

#[test]
fn a_session_whose_end_word_came_twice_is_yours_to_resume_at_once() {
    for noted in [false, true] {
        let decision = ending(Some(true), noted).decide();
        assert!(
            !decision
                .actions
                .iter()
                .any(|action| matches!(action, Action::StartSession { .. })),
            "{decision:?}"
        );
    }
}

#[test]
fn a_second_end_is_noted_and_reported_once() {
    let what = format!("{KEY}: its session ended a second time");
    assert_eq!(
        ending(Some(true), false).decide(),
        Decision {
            changes: vec![Change::Note {
                kind: NOTE,
                key: KEY.into(),
                value: json!(1),
            }],
            actions: vec![
                Action::Report {
                    source: source(KEY),
                    what: what.clone(),
                    detail:
                        "PR Watch started it again once. Resume on its row goes on from its plan."
                            .into(),
                    hint: None,
                },
                Action::Log(what),
            ],
        }
    );
    assert_eq!(ending(Some(true), true).decide(), Decision::default());
}

#[test]
fn a_ticket_with_no_ended_session_clears_its_note_and_its_error() {
    assert_eq!(
        ending(None, true).decide(),
        Decision {
            changes: vec![Change::Clear {
                kind: NOTE,
                key: KEY.into(),
            }],
            actions: vec![Action::Recovered(source(KEY))],
        }
    );
    assert_eq!(ending(None, false).decide(), Decision::default());
}

#[test]
fn a_failed_restart_waits_ten_minutes_before_trying_again() {
    let mut waiting = ending(Some(false), false);
    waiting.failed_at = Some(500);
    waiting.now = 500 + crate::rules::auto::RETRY_WAIT - 1;
    assert_eq!(waiting.decide(), Decision::default());

    waiting.now = 500 + crate::rules::auto::RETRY_WAIT;
    assert_eq!(
        waiting.decide(),
        Decision {
            changes: Vec::new(),
            actions: vec![Action::StartSession {
                key: KEY.into(),
                start: Start::Again,
            }],
        }
    );
}
