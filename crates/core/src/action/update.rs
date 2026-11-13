//! The words of the updates, `prw update <word>`, typed. Each is parsed once, by `Action::parse`.
use super::Parsed;
use crate::wire::usage;

/// A word of the updates.
#[derive(Debug, PartialEq, Eq)]
pub enum Update {
    Check,
    Apply,
    Auto,
    Skills,
    Status,
}

const USAGE: &str = "prw update check | apply | auto | skills | status";

/// The words after `update`.
pub(super) fn parse(rest: &[&str]) -> Parsed<Update> {
    match rest {
        ["check"] => Ok(Update::Check),
        ["apply"] => Ok(Update::Apply),
        ["auto"] => Ok(Update::Auto),
        ["skills"] => Ok(Update::Skills),
        ["status"] => Ok(Update::Status),
        _ => Err(usage(USAGE)),
    }
}

#[cfg(test)]
#[path = "tests/update.rs"]
mod tests;
