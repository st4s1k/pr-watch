use super::Parsed;
use prw_types::binary::Binary;
use prw_types::failure::usage;

#[derive(Debug, PartialEq, Eq)]
pub enum Update {
    Check,
    Apply,
    Auto,
    Skills,
    Releases,
    Status,
}

const USAGE: &str = "{bin} update check | apply | auto | skills | releases | status";

pub(super) fn parse(rest: &[&str]) -> Parsed<Update> {
    match rest {
        ["check"] => Ok(Update::Check),
        ["apply"] => Ok(Update::Apply),
        ["auto"] => Ok(Update::Auto),
        ["skills"] => Ok(Update::Skills),
        ["releases"] => Ok(Update::Releases),
        ["status"] => Ok(Update::Status),
        _ => Err(usage(Binary::said(USAGE))),
    }
}

#[cfg(test)]
#[path = "tests/update.rs"]
mod tests;
