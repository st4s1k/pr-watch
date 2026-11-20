//! The words of the ticket board's reader, `prw ticketboard <word>`, typed. Each is parsed once, by `Action::parse`.
use super::{not_how, Parsed, Word};
use crate::wire::Failure;

/// A word of the ticket board's reader.
#[derive(Debug, PartialEq, Eq)]
pub enum Ticketboard<'a> {
    /// `probe <folder>`: which service repo a folder is, and which story its branch is on.
    Probe(&'a str),
    /// `jira <folder> <ask>`: the Jira card of the folder's story. The ask is one JSON argument.
    Jira { folder: &'a str, ask: &'a str },
    /// `jira-probe <folder> <ask>`: what Jira says changed, and a save when one is due. The ask is one JSON argument.
    JiraProbe { folder: &'a str, ask: &'a str },
}

const USAGE: &str =
    "prw ticketboard probe <folder> | jira <folder> <ask> | jira-probe <folder> <ask>";

/// The line of a call that is not one of the words' forms (an ask that is not JSON, say).
pub fn ticketboard_usage() -> Failure {
    not_how(Word::Ticketboard, USAGE)
}

/// The words after `ticketboard`.
pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<Ticketboard<'a>> {
    match rest {
        ["probe", folder] => Ok(Ticketboard::Probe(folder)),
        ["jira", folder, ask] => Ok(Ticketboard::Jira { folder, ask }),
        ["jira-probe", folder, ask] => Ok(Ticketboard::JiraProbe { folder, ask }),
        _ => Err(ticketboard_usage()),
    }
}

#[cfg(test)]
#[path = "tests/ticketboard.rs"]
mod tests;
