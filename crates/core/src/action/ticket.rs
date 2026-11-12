//! The words of a ticket's own session, typed. Each is parsed once, by `Action::parse`. A call in a shape its word
//! does not take parses into the family's usage line (`Parsed`).
use super::Parsed;
use crate::wire::{usage, Failure};

/// A word of a ticket's own session.
#[derive(Debug, PartialEq, Eq)]
pub enum Ticket<'a> {
    Claim(&'a str),
    Unclaim(&'a str),
    Own {
        key: &'a str,
        why: &'a str,
    },
    Step {
        key: &'a str,
        step: &'a str,
    },
    PrStaged(&'a str),
    /// `ask <KEY> ...`: its owner reads the questions with their flags, in the order they were said.
    Ask(&'a str),
    Unask {
        key: &'a str,
        why: &'a [&'a str],
    },
    Question(&'a str),
    Decided {
        key: &'a str,
        id: &'a str,
        read: &'a [&'a str],
    },
    Repo {
        key: &'a str,
        name: &'a str,
    },
    Needed(&'a str),
    /// `ticket-needed-done [<KEY>] <id>`: with no key, the ticket of the session that says it.
    NeededDone {
        key: Option<&'a str>,
        id: &'a str,
    },
    /// `step` or `question` on a ticket, in a shape the word does not take. It still names its ticket: the owner
    /// checks the ticket first, then says the line.
    Wrong {
        key: &'a str,
        how: Failure,
    },
}

const USAGE: &str = "usage: prw claim-ticket <KEY> | unclaim-ticket <KEY> | own <KEY> \"<why>\" | pr-staged <KEY> --title \"<title>\" --message-file <file> --body-file <file> | step <KEY> read|plan|planned|build|test|pr|done | ask <KEY> \"<question>\" [--recommended \"<answer>\" [--why \"<line>\"]] [\"<question>\" ...] | unask <KEY> \"<why>\" | question <KEY> --for <role> --blocks <what|none> --file <json> [--pr <repo>#<PR>] | decided <KEY> <id> \"<what it read>\" | repo <KEY> <repo> | ticket-needed <KEY> --what \"<line>\" --why \"<line>\" | ticket-needed-done [<KEY>] <id> --why \"<line>\"";

/// What `shape` read, or the family's usage line.
pub(super) fn said(shape: Option<Ticket<'_>>) -> Parsed<Ticket<'_>> {
    shape.ok_or_else(|| usage(USAGE))
}

/// A word that names its ticket and takes `shape` after it: a ticket with another shape after it is `Wrong`.
pub(super) fn on_ticket<'a>(
    rest: &'a [&'a str],
    shape: impl FnOnce(&'a str, &'a [&'a str]) -> Option<Ticket<'a>>,
) -> Option<Ticket<'a>> {
    let (key, rest) = rest.split_first()?;
    Some(shape(key, rest).unwrap_or_else(|| Ticket::Wrong {
        key,
        how: usage(USAGE),
    }))
}

/// `unask <KEY> <why>`.
pub(super) fn unask<'a>(rest: &'a [&'a str]) -> Option<Ticket<'a>> {
    match rest {
        [key, why @ ..] if !why.is_empty() => Some(Ticket::Unask { key, why }),
        _ => None,
    }
}

/// `decided <KEY> <id> <what it read>`.
pub(super) fn decided<'a>(rest: &'a [&'a str]) -> Option<Ticket<'a>> {
    match rest {
        [key, id, read @ ..] if !read.is_empty() => Some(Ticket::Decided { key, id, read }),
        _ => None,
    }
}

/// `ticket-needed-done [<KEY>] <id>`.
pub(super) fn needed_done<'a>(rest: &'a [&'a str]) -> Option<Ticket<'a>> {
    match rest {
        [key, id] => Some(Ticket::NeededDone { key: Some(key), id }),
        [id] => Some(Ticket::NeededDone { key: None, id }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::wire::Args;

    fn parsed<'a>(words: &'a [&'a str]) -> Action<'a> {
        Action::parse(words, &Args::parse(&[]).expect("no flags")).expect("a word of prw")
    }

    #[test]
    fn a_ticket_word_parses_into_its_ticket_and_its_own_fields() {
        assert_eq!(
            parsed(&["claim-ticket", "SHOP-12"]),
            Action::Ticket(Ok(Ticket::Claim("SHOP-12")))
        );
        assert_eq!(
            parsed(&["step", "SHOP-12", "pr"]),
            Action::Ticket(Ok(Ticket::Step {
                key: "SHOP-12",
                step: "pr"
            }))
        );
        assert_eq!(
            parsed(&["ask", "SHOP-12", "which table", "which key"]),
            Action::Ticket(Ok(Ticket::Ask("SHOP-12")))
        );
        assert_eq!(
            parsed(&["unask", "SHOP-12", "found", "it"]),
            Action::Ticket(Ok(Ticket::Unask {
                key: "SHOP-12",
                why: &["found", "it"]
            }))
        );
        assert_eq!(
            parsed(&["decided", "SHOP-12", "3", "the note"]),
            Action::Ticket(Ok(Ticket::Decided {
                key: "SHOP-12",
                id: "3",
                read: &["the note"]
            }))
        );
        assert_eq!(
            parsed(&["ticket-needed-done", "SHOP-12", "3"]),
            Action::Ticket(Ok(Ticket::NeededDone {
                key: Some("SHOP-12"),
                id: "3"
            }))
        );
        assert_eq!(
            parsed(&["ticket-needed-done", "3"]),
            Action::Ticket(Ok(Ticket::NeededDone { key: None, id: "3" }))
        );
    }

    #[test]
    fn a_ticket_word_in_a_wrong_shape_parses_into_the_usage_line_and_keeps_a_ticket_to_check() {
        for words in [
            &["claim-ticket"][..],
            &["own", "SHOP-12"],
            &["pr-staged", "SHOP-12", "more"],
            &["step"],
            &["ask"],
            &["unask", "SHOP-12"],
            &["question"],
            &["decided", "SHOP-12", "3"],
            &["repo", "SHOP-12"],
            &["ticket-needed"],
            &["ticket-needed-done"],
        ] {
            assert_eq!(
                parsed(words),
                Action::Ticket(Err(usage(USAGE))),
                "{words:?}"
            );
        }
        // a ticket you are on stops `step` and `question` before the line of their shape
        for words in [
            &["step", "SHOP-12"][..],
            &["step", "SHOP-12", "pr", "more"],
            &["question", "SHOP-12", "more"],
        ] {
            assert_eq!(
                parsed(words),
                Action::Ticket(Ok(Ticket::Wrong {
                    key: "SHOP-12",
                    how: usage(USAGE)
                })),
                "{words:?}"
            );
        }
    }
}
