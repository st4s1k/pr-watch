use super::{not_how, Word};
use crate::wire::Args;
use prw_types::binary::Binary;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;

pub type Parsed<T> = Result<T, Failure>;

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
    Now(Parsed<&'a str>),
    Gone(Word),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Conflict<'a> {
    Solved(PrKey),
    Call { pr: PrKey, why: &'a str },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Merge<'a> {
    Wait { pr: PrKey, said: &'a [&'a str] },
    Unwait(PrKey),
    CheckCall { pr: PrKey, why: &'a str },
    After { pr: PrKey, key: &'a str },
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReviewQueue<'a> {
    Now { pr: PrKey, auto: bool },
    Stop(PrKey),
    Reset,
    Listed,
    Order(&'a [&'a str]),
}

pub(super) const FIX_WORDS: &str = "see {bin} guard words fix";
pub(super) const CONFLICT_WORDS: &str = "see {bin} guard words conflict";
pub(super) const QUEUE_WORDS: &str = "{bin} review-now|review-mine <repo> <pr> [--auto], {bin} mine-review-on|mine-review-off, {bin} review-stop <repo> <pr>, {bin} queue-order [<repo>#<pr> ... | --auto]";

pub(super) fn fix<'a>(
    word: Word,
    rest: &'a [&'a str],
    shape: impl FnOnce(PrKey, &'a [&'a str]) -> Option<Fix<'a>>,
) -> Parsed<Fix<'a>> {
    let [repo, number, rest @ ..] = rest else {
        return Err(usage(format!(
            "usage: {} {word} <repo> <pr> ...",
            Binary::name()
        )));
    };
    let pr = PrKey::said(repo, number)?;
    shape(pr, rest).ok_or_else(|| not_how(word, FIX_WORDS))
}

pub(super) fn resolve<'a>(rest: &'a [&'a str]) -> Parsed<Fix<'a>> {
    match rest {
        [repo, thread] => Ok(Fix::Resolve { repo, thread }),
        _ => Err(usage(Binary::said(
            "usage: {bin} resolve <repo> <thread id>",
        ))),
    }
}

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

pub(super) fn order<'a>(keys: &'a [&'a str], args: &Args) -> ReviewQueue<'a> {
    match keys {
        [] if args.has("--auto") => ReviewQueue::Reset,
        [] => ReviewQueue::Listed,
        keys => ReviewQueue::Order(keys),
    }
}

pub(super) fn doing<'a>(rest: &'a [&'a str], args: &Args) -> Parsed<&'a str> {
    let clear = args.has("--clear");
    let text = match rest {
        _ if clear => "",
        [repo, pr, text] if PrKey::said(repo, pr).is_ok() => text,
        [repo, pr] if PrKey::said(repo, pr).is_ok() => "",
        [_, text] => text,
        _ => "",
    };
    if text.is_empty() && !clear {
        return Err(usage(Binary::said(
            "usage: {bin} now <repo> <pr> \"<doing>\" [--waits <what> --on <who>] | --clear",
        )));
    }
    Ok(text)
}

#[cfg(test)]
#[path = "tests/pr.rs"]
mod tests;
