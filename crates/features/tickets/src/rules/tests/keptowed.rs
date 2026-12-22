use super::*;

const BEGAN: i64 = 100;
const NOW: i64 = 900;

fn owed(tries: u32) -> KeptOwed {
    KeptOwed {
        what: "For QA".into(),
        ticket: "ABC-13".into(),
        since: BEGAN,
        tries,
        ..KeptOwed::default()
    }
}

fn after(tries: u32, said: Option<&FinishOutcome>) -> (i64, bool, u32) {
    let kept = owed(tries).after_try(said, NOW);
    assert_eq!(
        (kept.what.as_str(), kept.ticket.as_str()),
        ("For QA", "ABC-13")
    );
    assert!(!kept.late);
    (kept.since, kept.resumed, kept.tries)
}

#[test]
fn a_told_session_or_nobody_to_tell_is_the_one_resume() {
    let told = FinishOutcome::Clear("told".into());
    for said in [None, Some(&told)] {
        for tries in 0..3 {
            assert_eq!(after(tries, said), (NOW, true, tries), "{said:?}");
        }
    }
}

#[test]
fn a_failed_try_is_tried_again_until_the_third_in_a_row() {
    for said in [
        FinishOutcome::Keep("told after".into()),
        FinishOutcome::NotTold("not told".into()),
    ] {
        assert_eq!(after(0, Some(&said)), (BEGAN, false, 1), "{said:?}");
        assert_eq!(after(1, Some(&said)), (BEGAN, false, 2), "{said:?}");
        assert_eq!(after(2, Some(&said)), (NOW, true, 3), "{said:?}");
    }
}

#[test]
fn a_note_kept_before_tries_were_counted_has_none() {
    let old = r#"{"what":"For QA","ticket":"ABC-13","since":100,"resumed":false,"late":false}"#;
    assert_eq!(serde_json::from_str::<KeptOwed>(old).unwrap(), owed(0));
}
