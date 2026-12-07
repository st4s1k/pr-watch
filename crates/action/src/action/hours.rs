use super::Parsed;
use prw_types::failure::usage;

#[derive(Debug, PartialEq, Eq)]
pub enum Hours<'a> {
    On,
    Off,
    Window { from: &'a str, to: &'a str },
}

const USAGE: &str =
    "usage: auto-review-hours <from> <to> | on | off   (local time, 24 h, e.g. 08:00 19:00)";

pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<Hours<'a>> {
    match rest {
        ["on"] => Ok(Hours::On),
        ["off"] => Ok(Hours::Off),
        [from, to] => Ok(Hours::Window { from, to }),
        _ => Err(usage(USAGE)),
    }
}

#[cfg(test)]
#[path = "tests/hours.rs"]
mod tests;
