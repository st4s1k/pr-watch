use super::*;

const RUN: i64 = 700;

fn next(kept: Option<&Kept>) -> Next {
    gone(kept).next()
}

fn gone(kept: Option<&Kept>) -> NoSession<'_> {
    NoSession {
        key: "ABC-101",
        repo: "payments",
        kept,
        run: RUN,
        step: Step::Pr,
        failed_at: None,
        now: 1_000,
    }
}

#[test]
fn a_note_from_before_reads_as_never_started_again_and_not_stuck() {
    assert_eq!(
        serde_json::from_str::<Kept>(r#"{"built":true,"ended":""}"#).unwrap(),
        Kept {
            built: true,
            ..Kept::default()
        }
    );
}

#[test]
fn a_part_never_begun_or_ended_by_pr_watch_begins_and_keeps_its_one_restart() {
    assert_eq!(next(None), Next::Begin(Kept::default()));
    let ended = Kept {
        built: true,
        ended: "its ticket stopped".into(),
        run: None,
        stuck: true,
    };
    assert_eq!(next(Some(&ended)), Next::Begin(Kept::default()));
}

#[test]
fn a_part_that_died_begins_again_once_per_run_of_its_ticket() {
    let again = Kept {
        run: Some(RUN),
        ..Kept::default()
    };
    for run in [None, Some(RUN - 1)] {
        let died = Kept {
            built: true,
            run,
            stuck: run.is_some(),
            ..Kept::default()
        };
        assert_eq!(next(Some(&died)), Next::Begin(again.clone()), "{run:?}");
    }
    let Next::GiveUp(given_up) = next(Some(&again)) else {
        panic!("a second death in one run starts nothing");
    };
    assert_eq!(
        given_up.report,
        Action::Report {
            source: "session-ended:ABC-101@payments".into(),
            what: "ABC-101: its session in payments ended a second time".into(),
            detail: "PR Watch started it again once. Its change in payments has no PR.".into(),
            hint: Some(
                "PR Watch does not start it again: make that change yourself. Not needed any more: take its `Also in:` line out of the plan."
                    .into()
            ),
        }
    );
    assert!(given_up.kept.stuck);
    assert_eq!(next(Some(&given_up.kept)), Next::Nothing, "told once");
}

#[test]
fn a_part_that_cannot_start_is_given_up_once_and_its_first_start_is_no_restart() {
    let given_up = gone(None).not_started("no git").unwrap();
    assert!(given_up.kept.stuck);
    assert_eq!(gone(Some(&given_up.kept)).not_started("no git"), None);
    assert_eq!(next(Some(&given_up.kept)), Next::Begin(Kept::default()));
}

#[test]
fn a_part_that_ended_twice_names_the_button_its_step_has() {
    let again = Kept {
        run: Some(RUN),
        ..Kept::default()
    };
    for (step, words) in [
        (Step::PlanReady, "Build it on the ticket starts it again."),
        (Step::Build, "Stop and Resume on the ticket start it again."),
        (Step::Test, "Stop and Resume on the ticket start it again."),
        (
            Step::Pr,
            "PR Watch does not start it again: make that change yourself.",
        ),
    ] {
        let gone = NoSession {
            step,
            ..gone(Some(&again))
        };
        let Next::GiveUp(GivenUp {
            report: Action::Report {
                hint: Some(hint), ..
            },
            ..
        }) = gone.next()
        else {
            panic!("{step:?}: a second death is reported");
        };
        assert!(hint.starts_with(words), "{step:?}: {hint}");
    }
}

#[test]
fn a_failed_start_waits_ten_minutes_before_the_next_and_is_given_up_only_at_pr() {
    let failed = |now: i64| NoSession {
        failed_at: Some(1_000),
        now,
        ..gone(None)
    };
    assert_eq!(failed(1_599).next(), Next::Nothing);
    assert_eq!(failed(1_600).next(), Next::Begin(Kept::default()));
    for step in [Step::PlanReady, Step::Build, Step::Test] {
        let early = NoSession { step, ..gone(None) };
        assert_eq!(early.not_started("no git"), None, "{step:?}");
    }
}
