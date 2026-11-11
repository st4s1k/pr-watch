//! The signs of a session in trouble, one function each over what the watch saw of it (`Seen`). Code reads them every
//! minute for free; only a sign that stays after one message wakes a model (`pulse`, `judge`). A quiet or slow session
//! is no sign: a foreground command may take 10 minutes and a build waits for the Mac.
use crate::record::Record;
use crate::tail::Call;

/// A Working session with no beat this long, in awake seconds.
pub const SILENT: i64 = 15 * 60;
/// A review still Working this long after its pass ended.
pub const OVER: i64 = 10 * 60;
/// A review that is done and silent this long, in awake seconds, is still running for nothing.
const QUIET: i64 = 5 * 60;
/// The same call and result this many times in a row.
const SAME_CALL: usize = 4;
/// The same error this many times in a row.
const SAME_ERROR: usize = 3;
/// Two calls taking turns, this many calls.
const TURNS: usize = 6;
/// Refusals in a row.
const REFUSALS: usize = 3;

/// What the watch saw of one session.
pub struct Seen<'a> {
    pub session: &'a Record,
    /// Awake seconds since its last beat.
    pub silent: i64,
    /// Whether work is still owed: the pass of a review, the step of a plan or build, the job of the rest.
    pub open: bool,
    /// Awake seconds since its work was over (a review's pass ended); none while it is not.
    pub over_for: Option<i64>,
    /// Its last calls, oldest first.
    pub calls: &'a [Call],
}

/// The signs, each with its word (the log and the judge's prompt say it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Silent,
    RefusedThenStopped,
    RefusalRun,
    Question,
    Looping,
    DoneStillRunning,
}

impl Sign {
    pub fn word(self) -> &'static str {
        match self {
            Sign::Silent => "silent",
            Sign::RefusedThenStopped => "refused-then-stopped",
            Sign::RefusalRun => "refusal-run",
            Sign::Question => "question",
            Sign::Looping => "looping",
            Sign::DoneStillRunning => "done-still-running",
        }
    }

    pub fn parse(word: &str) -> Option<Sign> {
        TABLE
            .iter()
            .map(|(sign, _)| *sign)
            .find(|sign| sign.word() == word)
    }

    /// What the log and the judge are told.
    pub fn says(self) -> &'static str {
        match self {
            Sign::Silent => "no beat for over 15 minutes",
            Sign::RefusedThenStopped => "a call was refused, then it stopped with work open",
            Sign::RefusalRun => "three calls refused in a row",
            Sign::Question => "it ended on a question nobody answers",
            Sign::Looping => "the same call or error again and again",
            Sign::DoneStillRunning => "its work is done and it still runs",
        }
    }
}

/// A Working session with no beat for over `SILENT`.
pub fn silent(seen: &Seen) -> bool {
    seen.session.state == "working" && seen.silent > SILENT
}

/// The last call was refused, then the session stopped with its work open.
pub fn refused_then_stopped(seen: &Seen) -> bool {
    seen.open && seen.session.event == "stop" && seen.calls.last().is_some_and(|call| call.refused)
}

/// A session at work with work owed, whose last calls were all refused. An idle one keeps its old calls: no sign.
pub fn refusal_run(seen: &Seen) -> bool {
    seen.open
        && seen.session.state == "working"
        && seen.calls.len() >= REFUSALS
        && seen.calls[seen.calls.len() - REFUSALS..]
            .iter()
            .all(|call| call.refused)
}

/// Idle with work open, its last words a question, and no line saying whom it waits for.
pub fn question(seen: &Seen) -> bool {
    seen.open
        && seen.session.state == "idle"
        && seen.session.line.waits.is_empty()
        && seen.session.now.trim_end().ends_with('?')
}

/// The last `count` calls are all the same call with the same result.
fn repeats(calls: &[Call], count: usize, same: impl Fn(&Call, &Call) -> bool) -> bool {
    calls.len() >= count
        && calls[calls.len() - count..]
            .windows(2)
            .all(|pair| same(&pair[0], &pair[1]))
}

/// A session at work with work owed, making the same call and getting the same result 4 times, the same call and error
/// 3 times, or two calls taking turns 6 times (OpenHands' rule).
pub fn looping(seen: &Seen) -> bool {
    if !seen.open || seen.session.state != "working" {
        return false;
    }
    let calls = seen.calls;
    let same_call = |a: &Call, b: &Call| a.what == b.what && a.result == b.result;
    let same_error = |a: &Call, b: &Call| a.error && b.error && same_call(a, b);
    let turns = calls.len() >= TURNS
        && calls[calls.len() - TURNS..]
            .windows(3)
            .all(|three| three[0].what == three[2].what)
        && calls[calls.len() - 1].what != calls[calls.len() - 2].what;
    repeats(calls, SAME_CALL, same_call) || repeats(calls, SAME_ERROR, same_error) || turns
}

/// A review still Working `OVER` after its pass ended, and no beat for `QUIET`: one that answers a question after its
/// pass keeps calling tools.
pub fn done_still_running(seen: &Seen) -> bool {
    seen.session.state == "working"
        && seen.silent > QUIET
        && seen.over_for.is_some_and(|over| over >= OVER)
}

/// A sign and the function that finds it.
type Finds = (Sign, fn(&Seen) -> bool);

/// The signs in the order they are looked for.
const TABLE: [Finds; 6] = [
    (Sign::DoneStillRunning, done_still_running),
    (Sign::RefusalRun, refusal_run),
    (Sign::RefusedThenStopped, refused_then_stopped),
    (Sign::Looping, looping),
    (Sign::Question, question),
    (Sign::Silent, silent),
];

/// The first sign the session shows, with those `skip` names left out.
pub fn of(seen: &Seen, skip: &[Sign]) -> Option<Sign> {
    TABLE
        .iter()
        .filter(|(sign, _)| !skip.contains(sign))
        .find(|(_, shows)| shows(seen))
        .map(|(sign, _)| *sign)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(state: &str, event: &str, now: &str) -> Record {
        Record {
            state: state.into(),
            event: event.into(),
            now: now.into(),
            ..Record::default()
        }
    }

    fn call(what: &str, result: &str, error: bool, refused: bool) -> Call {
        Call {
            what: what.into(),
            result: result.into(),
            error,
            refused,
        }
    }

    fn seen<'a>(session: &'a Record, calls: &'a [Call]) -> Seen<'a> {
        Seen {
            session,
            silent: 0,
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
        assert!(!silent(&at(SILENT)), "15 minutes exactly is not over");
        assert!(silent(&at(SILENT + 1)));
        let idle = session("idle", "stop", "");
        assert!(!silent(&Seen {
            silent: 3600,
            ..seen(&idle, &[])
        }));
    }

    #[test]
    fn one_refusal_then_a_stop_with_the_work_open() {
        let stopped = session("idle", "stop", "");
        let refused = [call("rm", "PR Watch's guard: no", true, true)];
        assert!(refused_then_stopped(&seen(&stopped, &refused)));
        let plain = [call("ls", "x", false, false)];
        assert!(!refused_then_stopped(&seen(&stopped, &plain)));
        let closed = Seen {
            open: false,
            ..seen(&stopped, &refused)
        };
        assert!(!refused_then_stopped(&closed));
    }

    #[test]
    fn three_refusals_in_a_row() {
        let working = session("working", "tool", "");
        let no = |what: &str| call(what, "PR Watch's guard: no", true, true);
        let calls = [call("ls", "", false, false), no("a"), no("b"), no("c")];
        assert!(refusal_run(&seen(&working, &calls)));
        assert!(!refusal_run(&seen(&working, &calls[..3])));
        let done = Seen {
            open: false,
            ..seen(&working, &calls)
        };
        assert!(!refusal_run(&done), "no work owed");
    }

    #[test]
    fn an_idle_session_ending_on_a_question_that_waits_for_no_one() {
        let asks = session("idle", "stop", "Should I use the old name?");
        assert!(question(&seen(&asks, &[])));
        let mut waiting = asks.clone();
        waiting.line.waits = "an answer".into();
        assert!(!question(&seen(&waiting, &[])));
        let said = session("idle", "stop", "Done.");
        assert!(!question(&seen(&said, &[])));
    }

    #[test]
    fn the_same_call_and_result_4_times_the_same_error_3_times_or_two_calls_in_turn_6_times() {
        let working = session("working", "tool", "");
        let same = |what: &str, result: &str, error| call(what, result, error, false);
        let four = vec![same("a", "x", false); 4];
        assert!(looping(&seen(&working, &four)));
        assert!(!looping(&seen(&working, &four[..3])));
        let errors = vec![same("b", "boom", true); 3];
        assert!(looping(&seen(&working, &errors)));
        let searches: Vec<Call> = (0..3)
            .map(|n| same(&format!("grep {n}"), "Exit code 1", true))
            .collect();
        assert!(
            !looping(&seen(&working, &searches)),
            "three different searches"
        );
        let done = Seen {
            open: false,
            ..seen(&working, &four)
        };
        assert!(!looping(&done), "no work owed");
        let idle = session("idle", "stop", "");
        assert!(
            !looping(&seen(&idle, &four)),
            "an idle session keeps its old calls"
        );
        let turns: Vec<Call> = (0..6)
            .map(|n| same(if n % 2 == 0 { "a" } else { "b" }, &n.to_string(), false))
            .collect();
        assert!(looping(&seen(&working, &turns)));
        assert!(!looping(&seen(&working, &turns[..5])));
        let moving: Vec<Call> = (0..6).map(|n| same(&n.to_string(), "x", false)).collect();
        assert!(!looping(&seen(&working, &moving)));
    }

    #[test]
    fn a_review_still_working_10_minutes_after_its_pass_ended() {
        let working = session("working", "tool", "");
        let over = |over_for| Seen {
            over_for,
            silent: QUIET + 1,
            ..seen(&working, &[])
        };
        assert!(done_still_running(&over(Some(OVER))));
        assert!(!done_still_running(&over(Some(OVER - 1))));
        assert!(!done_still_running(&over(None)));
        let answering = Seen {
            over_for: Some(OVER),
            silent: 30,
            ..seen(&working, &[])
        };
        assert!(!done_still_running(&answering), "it still calls tools");
    }

    #[test]
    fn a_quiet_or_slow_session_is_no_sign() {
        let working = session("working", "tool", "Running the tests");
        let calls = [call("cargo test", "ok", false, false)];
        let slow = Seen {
            silent: 14 * 60,
            ..seen(&working, &calls)
        };
        assert_eq!(of(&slow, &[]), None);
        let idle = session("idle", "stop", "All done.");
        assert_eq!(of(&seen(&idle, &[]), &[]), None);
    }

    #[test]
    fn the_first_sign_found_wins_and_a_skipped_one_is_left_out() {
        let working = session("working", "tool", "");
        let slow = Seen {
            silent: SILENT + 60,
            ..seen(&working, &[])
        };
        assert_eq!(of(&slow, &[]), Some(Sign::Silent));
        assert_eq!(of(&slow, &[Sign::Silent]), None);
        assert_eq!(Sign::parse("looping"), Some(Sign::Looping));
        assert_eq!(Sign::parse("none"), None);
    }
}
