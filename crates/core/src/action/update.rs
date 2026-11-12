//! The words of the updates, `prw update <word>`, typed. Each is parsed once, by `Action::parse`.
use super::{Parsed, Rest};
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
pub(super) fn parse(rest: Rest<'_>) -> Parsed<Update> {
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
mod tests {
    use super::*;

    #[test]
    fn a_word_of_the_updates_parses_once_and_any_other_shape_into_the_usage_line() {
        assert_eq!(parse(&["apply"]), Ok(Update::Apply));
        for rest in [&[][..], &["apply", "now"], &["later"]] {
            assert_eq!(parse(rest), Err(usage(USAGE)), "{rest:?}");
        }
    }
}
