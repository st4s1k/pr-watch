//! The words of the ticket board's reader, `prw ticketboard <word>`, typed. Each is parsed once, by `Action::parse`.
use super::{not_how, Parsed, Word};

/// A word of the ticket board's reader.
#[derive(Debug, PartialEq, Eq)]
pub enum Ticketboard<'a> {
    /// `probe <folder>`: which service repo a folder is, and which story its branch is on.
    Probe(&'a str),
}

const USAGE: &str = "prw ticketboard probe <folder>";

/// The words after `ticketboard`.
pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<Ticketboard<'a>> {
    match rest {
        ["probe", folder] => Ok(Ticketboard::Probe(folder)),
        _ => Err(not_how(Word::Ticketboard, USAGE)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_probe_parses_into_its_folder() {
        assert_eq!(parse(&["probe", "."]), Ok(Ticketboard::Probe(".")));
    }

    #[test]
    fn any_other_form_says_how_it_is_written() {
        for rest in [&[][..], &["probe"], &["probe", "a", "b"], &["board"]] {
            let line = parse(rest).expect_err("not a form of prw ticketboard").line;
            assert_eq!(
                line,
                "that is not how prw ticketboard is written: prw ticketboard probe <folder>"
            );
        }
    }
}
