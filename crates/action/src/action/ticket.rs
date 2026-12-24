use super::{Parsed, Word};
use prw_types::binary::Binary;
use prw_types::failure::{usage, Failure};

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
    WaitsFor {
        key: &'a str,
        siblings: &'a [&'a str],
    },
    PrStaged(&'a str),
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
    Decision {
        key: &'a str,
        text: &'a str,
    },
    Repo {
        key: &'a str,
        name: &'a str,
    },
    Needed(&'a str),
    Reopen(&'a str),
    Start(&'a str),
    NeededDone {
        key: Option<&'a str>,
        id: &'a str,
    },
    Wrong {
        key: &'a str,
        how: Failure,
    },
}

impl Ticket<'_> {
    pub fn chat_only(word: Word, key: &str) -> String {
        format!(
            "{} {} runs only in {key}'s chat, when the user asks",
            Binary::name(),
            word.as_str()
        )
    }
}

const USAGE: &str = "usage: {bin} claim-ticket <KEY> | unclaim-ticket <KEY> | yield <KEY> \"<why>\" | pr-staged <KEY> --title \"<title>\" --message-file <file> --body-file <file> | step <KEY> read|plan|planned|build|test|pr|done [--words <file>|none] | step <KEY> waits-for <SIBLING>... | ask <KEY> \"<question>\" [--recommended \"<answer>\" [--why \"<line>\"]] [\"<question>\" ...] | ask <KEY> --again \"<reply>\" | unask <KEY> \"<why>\" | question <KEY> --for <role> --blocks <what|none> --file <json> [--pr <repo>#<PR>] | decided <KEY> <id> \"<what it read>\" | decision <KEY> \"<decision>\" [--link <url>] | repo <KEY> <repo> | ticket-needed <KEY> --what \"<line>\" --why \"<line>\" | ticket-needed-done [<KEY>] <id> --why \"<line>\" | ticket-reopen <KEY> | ticket-start <KEY>";

pub(super) fn said(shape: Option<Ticket<'_>>) -> Parsed<Ticket<'_>> {
    shape.ok_or_else(|| usage(Binary::said(USAGE)))
}

pub(super) fn on_ticket<'a>(
    rest: &'a [&'a str],
    shape: impl FnOnce(&'a str, &'a [&'a str]) -> Option<Ticket<'a>>,
) -> Option<Ticket<'a>> {
    let (key, rest) = rest.split_first()?;
    Some(shape(key, rest).unwrap_or_else(|| Ticket::Wrong {
        key,
        how: usage(Binary::said(USAGE)),
    }))
}

pub(super) fn unask<'a>(rest: &'a [&'a str]) -> Option<Ticket<'a>> {
    match rest {
        [key, why @ ..] if !why.is_empty() => Some(Ticket::Unask { key, why }),
        _ => None,
    }
}

pub(super) fn decided<'a>(rest: &'a [&'a str]) -> Option<Ticket<'a>> {
    match rest {
        [key, id, read @ ..] if !read.is_empty() => Some(Ticket::Decided { key, id, read }),
        _ => None,
    }
}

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
