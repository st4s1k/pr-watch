//! The signs of a session in trouble, one function each over what the watch saw of it (`Seen`). Code reads them every
//! minute for free; only a sign that stays after one message wakes a model (`pulse`, `judge`). A quiet or slow session
//! is no sign: a foreground command may take 10 minutes and a build waits for the Mac.
use crate::keepgoing::IDLE;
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
    /// Awake seconds since its last event: how long an idle session has been idle.
    pub idle: i64,
    /// Whether a prompt or a run holds it: an approval, Claude Code's question dialog, a run in the background.
    pub held: bool,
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
    IdleOpen,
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
            Sign::IdleOpen => "idle-open",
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
            Sign::IdleOpen => "its turn ended with work open and no result",
        }
    }
}

/// A sign and the function that finds it.
type Finds = (Sign, fn(&Seen) -> bool);

/// The signs in the order they are looked for.
const TABLE: [Finds; 7] = [
    (Sign::DoneStillRunning, |seen: &Seen| {
        seen.done_still_running()
    }),
    (Sign::RefusalRun, |seen: &Seen| seen.refusal_run()),
    (Sign::RefusedThenStopped, |seen: &Seen| {
        seen.refused_then_stopped()
    }),
    (Sign::Looping, |seen: &Seen| seen.looping()),
    (Sign::Question, |seen: &Seen| seen.question()),
    (Sign::IdleOpen, |seen: &Seen| seen.idle_open()),
    (Sign::Silent, |seen: &Seen| seen.silent()),
];

impl Seen<'_> {
    /// A Working session with no beat for over `SILENT`.
    pub fn silent(&self) -> bool {
        self.session.state == "working" && self.silent > SILENT
    }

    /// The last call was refused, then the session stopped with its work open.
    pub fn refused_then_stopped(&self) -> bool {
        self.open
            && self.session.event == "stop"
            && self.calls.last().is_some_and(|call| call.refused)
    }

    /// A session at work with work owed, whose last calls were all refused. An idle one keeps its old calls: no sign.
    pub fn refusal_run(&self) -> bool {
        self.open
            && self.session.state == "working"
            && self.calls.len() >= REFUSALS
            && self.calls[self.calls.len() - REFUSALS..]
                .iter()
                .all(|call| call.refused)
    }

    /// Idle with work open, its last words a question, and no line saying whom it waits for.
    pub fn question(&self) -> bool {
        self.open
            && self.session.state == "idle"
            && self.session.line.waits.is_empty()
            && self.session.now.trim_end().ends_with('?')
    }

    /// Idle for `IDLE` with work open and nothing holding it: its turn ended with no result and nobody looks. One that
    /// waits for a person said so with `prw now --waits` and owes nothing (`Owed`).
    pub fn idle_open(&self) -> bool {
        self.open && !self.held && self.session.state == "idle" && self.idle >= IDLE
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
    pub fn looping(&self) -> bool {
        if !self.open || self.session.state != "working" {
            return false;
        }
        let calls = self.calls;
        let same_call = |a: &Call, b: &Call| a.what == b.what && a.result == b.result;
        let same_error = |a: &Call, b: &Call| a.error && b.error && same_call(a, b);
        let turns = calls.len() >= TURNS
            && calls[calls.len() - TURNS..]
                .windows(3)
                .all(|three| three[0].what == three[2].what)
            && calls[calls.len() - 1].what != calls[calls.len() - 2].what;
        Self::repeats(calls, SAME_CALL, same_call)
            || Self::repeats(calls, SAME_ERROR, same_error)
            || turns
    }

    /// A review still Working `OVER` after its pass ended, and no beat for `QUIET`: one that answers a question after its
    /// pass keeps calling tools.
    pub fn done_still_running(&self) -> bool {
        self.session.state == "working"
            && self.silent > QUIET
            && self.over_for.is_some_and(|over| over >= OVER)
    }

    /// The first sign the session shows, with those `skip` names left out.
    pub fn sign(&self, skip: &[Sign]) -> Option<Sign> {
        TABLE
            .iter()
            .filter(|(sign, _)| !skip.contains(sign))
            .find(|(_, shows)| shows(self))
            .map(|(sign, _)| *sign)
    }
}

#[cfg(test)]
#[path = "tests/signs.rs"]
mod tests;
