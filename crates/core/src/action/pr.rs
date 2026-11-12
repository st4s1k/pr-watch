//! The words about one PR, typed: the fix session's, the conflict session's, what a PR needs to merge and the
//! review queue. Each is parsed once, by `Action::parse`. A call in a shape its word does not take parses into
//! the word's own line and exit code (`Parsed`).
use super::{Rest, Word};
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
        ids: Rest<'a>,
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
    Wait { pr: PrKey, said: Rest<'a> },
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
    Order(Rest<'a>),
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
    rest: Rest<'a>,
    shape: impl FnOnce(PrKey, Rest<'a>) -> Option<Fix<'a>>,
) -> Parsed<Fix<'a>> {
    let [repo, number, rest @ ..] = rest else {
        return Err(usage(format!("usage: prw {word} <repo> <pr> ...")));
    };
    let pr = PrKey::said(repo, number)?;
    shape(pr, rest).ok_or_else(|| not_how(word, FIX_WORDS))
}

/// `resolve <repo> <thread id>`: the one word of the fix session that names a thread, not a PR.
pub(super) fn resolve(rest: Rest<'_>) -> Parsed<Fix<'_>> {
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
    rest: Rest<'a>,
    shape: impl FnOnce(Parsed<PrKey>, Rest<'a>) -> Option<Parsed<T>>,
) -> Parsed<T> {
    let shaped = match rest {
        [repo, number, rest @ ..] => shape(PrKey::said(repo, number), rest),
        _ => None,
    };
    shaped.unwrap_or_else(|| Err(not_how(word, how)))
}

/// The line of a word in a shape it does not take, with `how` it is written.
fn not_how(word: Word, how: &str) -> Failure {
    usage(format!("that is not how prw {word} is written: {how}"))
}

/// `queue-order`: the order as it is, the keys in a new order, or with `--auto` the order PR Watch picks.
pub(super) fn order<'a>(keys: Rest<'a>, args: &Args) -> ReviewQueue<'a> {
    match keys {
        [] if args.has("--auto") => ReviewQueue::Reset,
        [] => ReviewQueue::Listed,
        keys => ReviewQueue::Order(keys),
    }
}

/// `now <repo> <pr> <text>` or `now <KEY> <text>`: the line a session says it is doing, empty with `--clear`.
pub(super) fn doing<'a>(rest: Rest<'a>, args: &Args) -> Parsed<&'a str> {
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
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::wire::refused;

    fn parsed<'a>(words: Rest<'a>, flags: &[&str]) -> Action<'a> {
        let flags: Vec<String> = flags.iter().map(|flag| flag.to_string()).collect();
        Action::parse(words, &Args::parse(&flags).expect("the flags")).expect("a word of prw")
    }

    fn orders(number: u64) -> PrKey {
        PrKey::new("orders", number)
    }

    #[test]
    fn a_pr_word_parses_into_its_pr_and_its_own_fields() {
        assert_eq!(
            parsed(&["settled", "orders", "#7", "1,2", "fixed"], &[]),
            Action::Fix(Ok(Fix::Settled {
                pr: orders(7),
                ids: "1,2",
                outcome: "fixed",
                why: ""
            }))
        );
        assert_eq!(
            parsed(&["ack", "orders", "7", "1", "2"], &[]),
            Action::Fix(Ok(Fix::Ack {
                pr: orders(7),
                ids: &["1", "2"]
            }))
        );
        assert_eq!(
            parsed(&["resolve", "orders", "T_1"], &[]),
            Action::Fix(Ok(Fix::Resolve {
                repo: "orders",
                thread: "T_1"
            }))
        );
        assert_eq!(
            parsed(&["conflicts-call", "orders", "7", "two ways"], &[]),
            Action::Conflict(Ok(Conflict::Call {
                pr: orders(7),
                why: "two ways"
            }))
        );
        assert_eq!(
            parsed(&["wait", "orders", "7", "the", "release"], &[]),
            Action::Merge(Ok(Merge::Wait {
                pr: orders(7),
                said: &["the", "release"]
            }))
        );
        assert_eq!(
            parsed(&["review-mine", "orders", "7"], &[]),
            Action::ReviewQueue(Ok(ReviewQueue::Now(orders(7))))
        );
        assert_eq!(
            parsed(&["checkout-keep", "orders", "7"], &[]),
            Action::CheckoutKeep(Ok(orders(7)))
        );
        assert_eq!(
            parsed(&["pr-edit", "orders#7"], &[]),
            Action::PrEdit(Ok(orders(7)))
        );
    }

    #[test]
    fn the_queue_order_and_the_live_line_read_their_flag() {
        assert_eq!(
            parsed(&["queue-order"], &["--auto"]),
            Action::ReviewQueue(Ok(ReviewQueue::Reset))
        );
        assert_eq!(
            parsed(&["queue-order"], &[]),
            Action::ReviewQueue(Ok(ReviewQueue::Listed))
        );
        assert_eq!(
            parsed(&["queue-order", "orders#7", "orders#3"], &["--auto"]),
            Action::ReviewQueue(Ok(ReviewQueue::Order(&["orders#7", "orders#3"])))
        );
        assert_eq!(
            parsed(&["now", "orders", "7", "reads the diff"], &[]),
            Action::Fix(Ok(Fix::Now(Ok("reads the diff"))))
        );
        assert_eq!(
            parsed(&["now", "SHOP-12", "writes the plan"], &[]),
            Action::Fix(Ok(Fix::Now(Ok("writes the plan"))))
        );
        assert_eq!(
            parsed(&["now", "orders", "7"], &["--clear"]),
            Action::Fix(Ok(Fix::Now(Ok(""))))
        );
    }

    #[test]
    fn a_pr_word_in_a_wrong_shape_parses_into_its_own_line_and_exit_code() {
        let no_number = || refused("x is not a PR number");
        let not_how =
            |word: &str, how: &str| usage(format!("that is not how prw {word} is written: {how}"));
        // a word of the fix session reads its number first, then its shape
        assert_eq!(
            parsed(&["open", "orders"], &[]),
            Action::Fix(Err(usage("usage: prw open <repo> <pr> ...")))
        );
        assert_eq!(
            parsed(&["open", "orders", "x", "more"], &[]),
            Action::Fix(Err(no_number()))
        );
        assert_eq!(
            parsed(&["open", "orders", "7", "more"], &[]),
            Action::Fix(Err(not_how("open", "see prw guard words fix")))
        );
        assert_eq!(
            parsed(&["resolve", "orders"], &[]),
            Action::Fix(Err(usage("usage: prw resolve <repo> <thread id>")))
        );
        // the other families read the shape first
        assert_eq!(
            parsed(&["conflicts-solved", "orders", "x", "more"], &[]),
            Action::Conflict(Err(not_how(
                "conflicts-solved",
                "see prw guard words conflict"
            )))
        );
        assert_eq!(
            parsed(&["conflicts-solved", "orders", "x"], &[]),
            Action::Conflict(Err(no_number()))
        );
        assert_eq!(
            parsed(&["unwait", "orders"], &[]),
            Action::Merge(Err(not_how("unwait", "see prw guard words fix")))
        );
        assert_eq!(
            parsed(&["check-call", "orders", "x", "why"], &[]),
            Action::Merge(Err(no_number()))
        );
        assert_eq!(
            parsed(&["review-stop", "orders"], &[]),
            Action::ReviewQueue(Err(not_how("review-stop", QUEUE_WORDS)))
        );
        assert_eq!(
            parsed(&["review-now", "orders", "x"], &[]),
            Action::ReviewQueue(Err(no_number()))
        );
        // three words whose second is no number are no `<KEY> <text>` either
        for words in [&["now"][..], &["now", "orders", "x", "reads the diff"]] {
            assert_eq!(
                parsed(words, &[]),
                Action::Fix(Ok(Fix::Now(Err(usage(
                    "usage: prw now <repo> <pr> \"<doing>\" [--waits <what> --on <who>] | --clear"
                )))))
            );
        }
        assert_eq!(
            parsed(&["checkout", "orders", "x"], &[]),
            Action::Checkout(Err(no_number()))
        );
        assert_eq!(
            parsed(&["reply", "orders", "x", "12", "done"], &[]),
            Action::Reply {
                pr: Err(no_number()),
                id: "12",
                text: &["done"]
            }
        );
        assert_eq!(
            parsed(&["pr-edit", "orders"], &[]),
            Action::PrEdit(Err(refused("orders is not a PR (repo#number)")))
        );
    }
}
