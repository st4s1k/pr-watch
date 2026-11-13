//! The words about one PR, typed: the fix session's, the conflict session's, what a PR needs to merge and the
//! review queue. Each is parsed once, by `Action::parse`. A call in a shape its word does not take parses into
//! the word's own line and exit code (`Parsed`).
use super::{not_how, Word};
use crate::prkey::PrKey;
use crate::wire::{usage, Args, Failure};

/// What the arguments of a word parse into: the typed call, or the line and exit code of a shape the word does
/// not take. The word's owner says that line after its own checks (the db opens, the session is one PR Watch
/// started), in the order it did when it read the arguments itself.
pub type Parsed<T> = Result<T, Failure>;

/// A word of the fix session.
#[derive(Debug, PartialEq, Eq)]
pub enum Fix<'a> {
    Open(PrKey),
    Ack {
        pr: PrKey,
        ids: &'a [&'a str],
    },
    Settled {
        pr: PrKey,
        ids: &'a str,
        outcome: &'a str,
        why: &'a str,
    },
    YourCall {
        pr: PrKey,
        id: &'a str,
        why: &'a str,
    },
    Change {
        pr: PrKey,
        what: &'a str,
    },
    Claim(PrKey),
    Unclaim(PrKey),
    NetFailed {
        pr: PrKey,
        step: &'a str,
        error: &'a str,
    },
    PostReplies(PrKey),
    Waiting(PrKey),
    Threads(PrKey),
    Resolve {
        repo: &'a str,
        thread: &'a str,
    },
    /// `now`: the line a session says it is doing, empty to clear it. A call with no line is said after the
    /// session is known, so it is parsed apart from the family's own shape.
    Now(Parsed<&'a str>),
    /// An old word: it only names the word that replaced it.
    Gone(Word),
}

/// A word of the conflict session.
#[derive(Debug, PartialEq, Eq)]
pub enum Conflict<'a> {
    Solved(PrKey),
    Call { pr: PrKey, why: &'a str },
}

/// A word of what a PR needs to merge.
#[derive(Debug, PartialEq, Eq)]
pub enum Merge<'a> {
    Wait { pr: PrKey, said: &'a [&'a str] },
    Unwait(PrKey),
    CheckCall { pr: PrKey, why: &'a str },
}

/// A word of the review queue.
#[derive(Debug, PartialEq, Eq)]
pub enum ReviewQueue<'a> {
    /// `review-now`, or `review-mine` for a PR of your own.
    Now(PrKey),
    Stop(PrKey),
    /// `queue-order --auto`: the order PR Watch picks.
    Reset,
    /// `queue-order`: the order as it is.
    Listed,
    /// `queue-order <repo>#<pr> ...`: these first, in this order.
    Order(&'a [&'a str]),
}

/// Where the words of the fix session are listed; a merge word says the same.
pub(super) const FIX_WORDS: &str = "see prw guard words fix";
/// Where the words of the conflict session are listed.
pub(super) const CONFLICT_WORDS: &str = "see prw guard words conflict";
/// How the words of the review queue are written.
pub(super) const QUEUE_WORDS: &str = "prw review-now|review-mine <repo> <pr>, prw mine-review-on|mine-review-off, prw review-stop <repo> <pr>, prw queue-order [<repo>#<pr> ... | --auto]";

/// A word of the fix session about one PR. Its number is read first, then `shape` reads the words after it.
pub(super) fn fix<'a>(
    word: Word,
    rest: &'a [&'a str],
    shape: impl FnOnce(PrKey, &'a [&'a str]) -> Option<Fix<'a>>,
) -> Parsed<Fix<'a>> {
    let [repo, number, rest @ ..] = rest else {
        return Err(usage(format!("usage: prw {word} <repo> <pr> ...")));
    };
    let pr = PrKey::said(repo, number)?;
    shape(pr, rest).ok_or_else(|| not_how(word, FIX_WORDS))
}

/// `resolve <repo> <thread id>`: the one word of the fix session that names a thread, not a PR.
pub(super) fn resolve<'a>(rest: &'a [&'a str]) -> Parsed<Fix<'a>> {
    match rest {
        [repo, thread] => Ok(Fix::Resolve { repo, thread }),
        _ => Err(usage("usage: prw resolve <repo> <thread id>")),
    }
}

/// A word of another family about one PR. `shape` reads the words after `<repo> <pr>` before the number is: a
/// wrong shape says `how` the word is written, and only a right one says a number that is none.
pub(super) fn on_pr<'a, T>(
    word: Word,
    how: &str,
    rest: &'a [&'a str],
    shape: impl FnOnce(Parsed<PrKey>, &'a [&'a str]) -> Option<Parsed<T>>,
) -> Parsed<T> {
    let shaped = match rest {
        [repo, number, rest @ ..] => shape(PrKey::said(repo, number), rest),
        _ => None,
    };
    shaped.unwrap_or_else(|| Err(not_how(word, how)))
}

/// `queue-order`: the order as it is, the keys in a new order, or with `--auto` the order PR Watch picks.
pub(super) fn order<'a>(keys: &'a [&'a str], args: &Args) -> ReviewQueue<'a> {
    match keys {
        [] if args.has("--auto") => ReviewQueue::Reset,
        [] => ReviewQueue::Listed,
        keys => ReviewQueue::Order(keys),
    }
}

/// `now <repo> <pr> <text>` or `now <KEY> <text>`: the line a session says it is doing, empty with `--clear`.
pub(super) fn doing<'a>(rest: &'a [&'a str], args: &Args) -> Parsed<&'a str> {
    let clear = args.has("--clear");
    let text = match rest {
        _ if clear => "",
        [repo, pr, text] if PrKey::said(repo, pr).is_ok() => text,
        [_, text] => text,
        _ => "",
    };
    if text.is_empty() && !clear {
        return Err(usage(
            "usage: prw now <repo> <pr> \"<doing>\" [--waits <what> --on <who>] | --clear",
        ));
    }
    Ok(text)
}

#[cfg(test)]
#[path = "tests/pr.rs"]
mod tests;
