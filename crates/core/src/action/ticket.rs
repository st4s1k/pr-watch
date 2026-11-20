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
    /// `decision <KEY> "<decision>"`: keeps a decision on the story; `--link <url>` is optional.
    Decision {
        key: &'a str,
        text: &'a str,
    },
    Repo {
        key: &'a str,
        name: &'a str,
    },
    Needed(&'a str),
    /// `ticket-reopen <KEY>`: reopens the ticket in Jira, in its own Ticket chat on your ask.
    Reopen(&'a str),
    /// `ticket-start <KEY>`: starts the fix session of a done ticket, in its own Ticket chat on your ask.
    Start(&'a str),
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

const USAGE: &str = "usage: prw claim-ticket <KEY> | unclaim-ticket <KEY> | yield <KEY> \"<why>\" | pr-staged <KEY> --title \"<title>\" --message-file <file> --body-file <file> | step <KEY> read|plan|planned|build|test|pr|done | ask <KEY> \"<question>\" [--recommended \"<answer>\" [--why \"<line>\"]] [\"<question>\" ...] | ask <KEY> --again \"<reply>\" | unask <KEY> \"<why>\" | question <KEY> --for <role> --blocks <what|none> --file <json> [--pr <repo>#<PR>] | decided <KEY> <id> \"<what it read>\" | decision <KEY> \"<decision>\" [--link <url>] | repo <KEY> <repo> | ticket-needed <KEY> --what \"<line>\" --why \"<line>\" | ticket-needed-done [<KEY>] <id> --why \"<line>\" | ticket-reopen <KEY> | ticket-start <KEY>";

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
#[path = "tests/ticket.rs"]
mod tests;
