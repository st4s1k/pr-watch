use super::*;

const KEY: &str = "PRJ-7";

fn ending(last: LastEnd, noted: bool) -> Ending<'static> {
    Ending {
        key: KEY,
        last,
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
        ending(LastEnd::First, false).decide(),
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
    let mut off = ending(LastEnd::First, false);
    off.again = false;
    assert_eq!(off.decide(), Decision::default());
}

#[test]
fn a_session_the_watch_closed_is_not_started_again_by_the_check() {
    let mut parked = ending(LastEnd::First, false);
    parked.parked = true;
    assert_eq!(parked.decide(), Decision::default());
}

#[test]
fn a_session_whose_end_word_came_twice_is_yours_to_resume_at_once() {
    for noted in [false, true] {
        let decision = ending(LastEnd::Second, noted).decide();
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
        ending(LastEnd::Second, false).decide(),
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
    assert_eq!(ending(LastEnd::Second, true).decide(), Decision::default());
}

#[test]
fn a_ticket_with_no_ended_session_clears_its_note_and_its_error() {
    assert_eq!(
        ending(LastEnd::None, true).decide(),
        Decision {
            changes: vec![Change::Clear {
                kind: NOTE,
                key: KEY.into(),
            }],
            actions: vec![Action::Recovered(source(KEY))],
        }
    );
    assert_eq!(ending(LastEnd::None, false).decide(), Decision::default());
}

#[test]
fn an_ended_session_that_cannot_be_read_waits_for_you_and_keeps_its_note() {
    for noted in [false, true] {
        assert_eq!(ending(LastEnd::Unread, noted).decide(), Decision::default());
    }
}

#[test]
fn a_failed_restart_waits_ten_minutes_before_trying_again() {
    let mut waiting = ending(LastEnd::First, false);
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

fn base_eligibility() -> EndedEligibility {
    EndedEligibility {
        step: Some(Step::Plan),
        block: EndedBlock::None,
        session: SessionState::Ended { done_since: false },
        over: false,
    }
}

#[test]
fn over_ticket_in_testing_done_not_mine_or_delivered_stays_quiet() {
    assert!(!OverCheck {
        read: ReadPresence::Mine,
        done_in_jira: false,
        delivered_status: false,
        pr_delivered: false
    }
    .over());
    for over in [
        OverCheck {
            read: ReadPresence::Missing,
            done_in_jira: false,
            delivered_status: false,
            pr_delivered: false,
        },
        OverCheck {
            read: ReadPresence::NotMine,
            done_in_jira: false,
            delivered_status: false,
            pr_delivered: false,
        },
        OverCheck {
            read: ReadPresence::Mine,
            done_in_jira: true,
            delivered_status: false,
            pr_delivered: false,
        },
        OverCheck {
            read: ReadPresence::Mine,
            done_in_jira: false,
            delivered_status: true,
            pr_delivered: false,
        },
        OverCheck {
            read: ReadPresence::Mine,
            done_in_jira: false,
            delivered_status: false,
            pr_delivered: true,
        },
    ] {
        assert!(over.over());
    }
}

#[test]
fn open_question_or_open_for_others_blocks_ended_while_note_for_others_allows_it() {
    assert!(base_eligibility().eligible());
    let mut with_question = base_eligibility();
    with_question.block = EndedBlock::QuestionOpen;
    assert!(!with_question.eligible());

    let mut parked = base_eligibility();
    parked.block = EndedBlock::Parked;
    assert!(!parked.eligible());

    let mut done_since = base_eligibility();
    done_since.session = SessionState::Ended { done_since: true };
    assert!(!done_since.eligible());

    let mut over = base_eligibility();
    over.over = true;
    assert!(!over.eligible());

    assert!(EndedEligibility::line(LastEnd::None).is_none());
    let line = EndedEligibility::line(LastEnd::First).unwrap();
    assert_eq!(line["text"], "Its session ended");
    assert_eq!(line["tone"], "you");
}

#[test]
fn resume_guard_refuses_missing_session_or_someone_on_it() {
    assert_eq!(
        ResumeGuard {
            eligible: false,
            on_it: None
        }
        .decide(),
        ResumeOutcome::Missing
    );
    assert_eq!(
        ResumeGuard {
            eligible: true,
            on_it: Some("PRJ-7: someone is on it")
        }
        .decide(),
        ResumeOutcome::OnIt("PRJ-7: someone is on it".into())
    );
    assert_eq!(
        ResumeGuard {
            eligible: true,
            on_it: None
        }
        .decide(),
        ResumeOutcome::Ready
    );
}

#[test]
fn resume_guard_returns_ready_when_eligible_and_free() {
    assert_eq!(
        ResumeGuard {
            eligible: true,
            on_it: None
        }
        .decide(),
        ResumeOutcome::Ready
    );
}

#[test]
fn resume_guard_returns_missing_when_not_eligible() {
    assert_eq!(
        ResumeGuard {
            eligible: false,
            on_it: Some("PRJ-7: busy")
        }
        .decide(),
        ResumeOutcome::Missing
    );
}

#[test]
fn step_can_end_matches_session_steps_only() {
    assert!(EndedEligibility::step_can_end(Some(Step::Plan)));
    assert!(EndedEligibility::step_can_end(Some(Step::Build)));
    assert!(!EndedEligibility::step_can_end(Some(Step::Done)));
    assert!(!EndedEligibility::step_can_end(None));
}

#[test]
fn an_ended_session_error_is_kept_apart_for_each_ticket_under_the_note_name() {
    assert_eq!(source(KEY), "session-ended:PRJ-7");
    assert_ne!(source(KEY), source("PRJ-8"));
}
