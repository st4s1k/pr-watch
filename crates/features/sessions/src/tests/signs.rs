use super::*;

fn session(state: &str, event: &str, now: &str) -> Record {
    Record {
        state: state.into(),
        event: event.into(),
        now: now.into(),
        ..Record::new("test-1".parse().unwrap())
    }
}

fn call(what: &str, result: &str, error: bool, refused: bool) -> Call {
    Call {
        what: what.into(),
        result: result.into(),
        error,
        refused,
        ..Call::default()
    }
}

fn seen<'a>(session: &'a Record, calls: &'a [Call]) -> Seen<'a> {
    Seen {
        session,
        silent: 0,
        idle: 0,
        held: false,
        open: true,
        over_for: None,
        calls,
    }
}

#[test]
fn working_with_no_beat_over_15_minutes_is_silent() {
    let working = session("working", "tool", "");
    let at = |silent| Seen {
        silent,
        ..seen(&working, &[])
    };
    assert!(!Seen::silent(&at(SILENT)), "15 minutes exactly is not over");
    assert!(Seen::silent(&at(SILENT + 1)));
    let idle = session("idle", "stop", "");
    assert!(!Seen::silent(&Seen {
        silent: 3600,
        ..seen(&idle, &[])
    }));
}

#[test]
fn one_refusal_then_a_stop_with_the_work_open() {
    let stopped = session("idle", "stop", "");
    let refused = [call("rm", "PR Watch's guard: no", true, true)];
    assert!(Seen::refused_then_stopped(&seen(&stopped, &refused)));
    let plain = [call("ls", "x", false, false)];
    assert!(!Seen::refused_then_stopped(&seen(&stopped, &plain)));
    let closed = Seen {
        open: false,
        ..seen(&stopped, &refused)
    };
    assert!(!Seen::refused_then_stopped(&closed));
}

#[test]
fn three_refusals_in_a_row() {
    let working = session("working", "tool", "");
    let no = |what: &str| call(what, "PR Watch's guard: no", true, true);
    let calls = [call("ls", "", false, false), no("a"), no("b"), no("c")];
    assert!(Seen::refusal_run(&seen(&working, &calls)));
    assert!(!Seen::refusal_run(&seen(&working, &calls[..3])));
    let done = Seen {
        open: false,
        ..seen(&working, &calls)
    };
    assert!(!Seen::refusal_run(&done), "no work owed");
}

#[test]
fn an_idle_session_ending_on_a_question_that_waits_for_no_one() {
    let asks = session("idle", "stop", "Should I use the old name?");
    assert!(Seen::question(&seen(&asks, &[])));
    let mut waiting = asks.clone();
    waiting.line.waits = "an answer".into();
    assert!(!Seen::question(&seen(&waiting, &[])));
    let said = session("idle", "stop", "Done.");
    assert!(!Seen::question(&seen(&said, &[])));
}

#[test]
fn the_same_call_and_result_4_times_the_same_error_3_times_or_two_calls_in_turn_6_times() {
    let working = session("working", "tool", "");
    let same = |what: &str, result: &str, error| call(what, result, error, false);
    let four = vec![same("a", "x", false); 4];
    assert!(Seen::looping(&seen(&working, &four)));
    assert!(!Seen::looping(&seen(&working, &four[..3])));
    let errors = vec![same("b", "boom", true); 3];
    assert!(Seen::looping(&seen(&working, &errors)));
    let searches: Vec<Call> = (0..3)
        .map(|n| same(&format!("grep {n}"), "Exit code 1", true))
        .collect();
    assert!(
        !Seen::looping(&seen(&working, &searches)),
        "three different searches"
    );
    let done = Seen {
        open: false,
        ..seen(&working, &four)
    };
    assert!(!Seen::looping(&done), "no work owed");
    let idle = session("idle", "stop", "");
    assert!(
        !Seen::looping(&seen(&idle, &four)),
        "an idle session keeps its old calls"
    );
    let turns: Vec<Call> = (0..6)
        .map(|n| same(if n % 2 == 0 { "a" } else { "b" }, &n.to_string(), false))
        .collect();
    assert!(Seen::looping(&seen(&working, &turns)));
    assert!(!Seen::looping(&seen(&working, &turns[..5])));
    let moving: Vec<Call> = (0..6).map(|n| same(&n.to_string(), "x", false)).collect();
    assert!(!Seen::looping(&seen(&working, &moving)));
}

#[test]
fn a_review_still_working_10_minutes_after_its_pass_ended() {
    let working = session("working", "tool", "");
    let over = |over_for| Seen {
        over_for,
        silent: QUIET + 1,
        ..seen(&working, &[])
    };
    assert!(Seen::done_still_running(&over(Some(OVER))));
    assert!(!Seen::done_still_running(&over(Some(OVER - 1))));
    assert!(!Seen::done_still_running(&over(None)));
    let answering = Seen {
        over_for: Some(OVER),
        silent: 30,
        ..seen(&working, &[])
    };
    assert!(
        !Seen::done_still_running(&answering),
        "it still calls tools"
    );
}

#[test]
fn a_quiet_or_slow_session_is_no_sign() {
    let working = session("working", "tool", "Running the tests");
    let calls = [call("cargo test", "ok", false, false)];
    let slow = Seen {
        silent: 14 * 60,
        ..seen(&working, &calls)
    };
    assert_eq!(Seen::sign(&slow, &[]), None);
    let idle = session("idle", "stop", "All done.");
    assert_eq!(Seen::sign(&seen(&idle, &[]), &[]), None);
}

#[test]
fn the_first_sign_found_wins_and_a_skipped_one_is_left_out() {
    let working = session("working", "tool", "");
    let slow = Seen {
        silent: SILENT + 60,
        ..seen(&working, &[])
    };
    assert_eq!(Seen::sign(&slow, &[]), Some(Sign::Silent));
    assert_eq!(Seen::sign(&slow, &[Sign::Silent]), None);
    assert_eq!(Sign::parse("looping"), Some(Sign::Looping));
    assert_eq!(Sign::parse("none"), None);
}

#[test]
fn idle_with_work_open_and_no_result_is_a_sign_after_two_minutes() {
    let idle = session("idle", "stop", "");
    let at = |idle_for| Seen {
        idle: idle_for,
        ..seen(&idle, &[])
    };
    assert!(!Seen::idle_open(&at(crate::keepgoing::IDLE - 1)));
    assert!(Seen::idle_open(&at(crate::keepgoing::IDLE)));
    assert_eq!(at(crate::keepgoing::IDLE).sign(&[]), Some(Sign::IdleOpen));
    let closed = Seen {
        open: false,
        ..at(3600)
    };
    assert!(!Seen::idle_open(&closed), "nothing is owed");
    let working = session("working", "tool", "");
    let busy = Seen {
        idle: 3600,
        ..seen(&working, &[])
    };
    assert!(!Seen::idle_open(&busy), "it works");
}

#[test]
fn a_prompt_or_a_run_that_holds_the_window_is_no_idle_sign() {
    let idle = session("idle", "stop", "");
    let held = Seen {
        idle: 3600,
        held: true,
        ..seen(&idle, &[])
    };
    assert!(!Seen::idle_open(&held));
}

#[test]
fn an_unknown_skill_answer_is_counted() {
    let unknown = |error: bool, result: &str| crate::tail::Call {
        what: "Skill {\"skill\":\"prw:prw-pr-fix\"}".into(),
        result: result.into(),
        error,
        refused: false,
        ..crate::tail::Call::default()
    };
    let calls = [
        unknown(true, "Unknown skill: prw:prw-pr-fix"),
        unknown(false, "Launching skill"),
        unknown(true, "Unknown skill: prw:pr-fix"),
    ];
    assert_eq!(crate::skillcheck::refused_in(&calls), 2);
    assert_eq!(crate::skillcheck::refused_in(&calls[1..2]), 0);
}
