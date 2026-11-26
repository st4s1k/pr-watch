use crate::keepgoing::IDLE;
use crate::record::Record;
use crate::tail::Call;

pub const SILENT: i64 = 15 * 60;
pub const OVER: i64 = 10 * 60;
const QUIET: i64 = 5 * 60;
const SAME_CALL: usize = 4;
const SAME_ERROR: usize = 3;
const TURNS: usize = 6;
const REFUSALS: usize = 3;

pub struct Seen<'a> {
    pub session: &'a Record,
    pub silent: i64,
    pub idle: i64,
    pub held: bool,
    pub open: bool,
    pub over_for: Option<i64>,
    pub calls: &'a [Call],
}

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

type Finds = (Sign, fn(&Seen) -> bool);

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
    pub fn silent(&self) -> bool {
        self.session.state == "working" && self.silent > SILENT
    }

    pub fn refused_then_stopped(&self) -> bool {
        self.open
            && self.session.event == "stop"
            && self.calls.last().is_some_and(|call| call.refused)
    }

    pub fn refusal_run(&self) -> bool {
        self.open
            && self.session.state == "working"
            && self.calls.len() >= REFUSALS
            && self.calls[self.calls.len() - REFUSALS..]
                .iter()
                .all(|call| call.refused)
    }

    pub fn question(&self) -> bool {
        self.open
            && self.session.state == "idle"
            && self.session.line.waits.is_empty()
            && self.session.now.trim_end().ends_with('?')
    }

    pub fn idle_open(&self) -> bool {
        self.open && !self.held && self.session.state == "idle" && self.idle >= IDLE
    }

    fn repeats(calls: &[Call], count: usize, same: impl Fn(&Call, &Call) -> bool) -> bool {
        calls.len() >= count
            && calls[calls.len() - count..]
                .windows(2)
                .all(|pair| same(&pair[0], &pair[1]))
    }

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

    pub fn done_still_running(&self) -> bool {
        self.session.state == "working"
            && self.silent > QUIET
            && self.over_for.is_some_and(|over| over >= OVER)
    }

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
