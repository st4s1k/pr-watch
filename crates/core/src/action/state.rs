//! The words of the door, `prw state move | list | moves | forget`, typed. Each is parsed once, by `Action::parse`.
//! A call in a shape no word of the door takes parses into its usage line (`Parsed`).
use super::Parsed;
use crate::wire::usage;

/// A word of the door, for any table.
#[derive(Debug, PartialEq, Eq)]
pub enum State<'a> {
    Move {
        tbl: &'a str,
        key: &'a str,
        event: &'a str,
    },
    /// `list [<table>]`: every table's states, or one table's.
    List(Option<&'a str>),
    Moves,
    Forget {
        tbl: &'a str,
        key: &'a str,
    },
}

impl State<'_> {
    /// How `move` is written: its owner says it too, for a move with no `--by`.
    pub const MOVE: &'static str = "usage: prw state move <table> <key> <event> --by <you|app|check|session:id> [--version <n>] [--why <text>]";
}

/// The words after `state`, when the first is none of the flow's.
pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<State<'a>> {
    match rest {
        ["move", tbl, key, event] => Ok(State::Move { tbl, key, event }),
        ["move", ..] => Err(usage(State::MOVE)),
        ["list"] => Ok(State::List(None)),
        ["list", tbl] => Ok(State::List(Some(tbl))),
        ["moves"] => Ok(State::Moves),
        ["forget", tbl, key] => Ok(State::Forget { tbl, key }),
        _ => Err(usage(
            "usage: prw state move | list [<table>] | moves [--since <day>] | forget <table> <key> | pictures | done | job | change | item | items",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_of_the_door_parses_into_its_table_and_its_key() {
        assert_eq!(
            parse(&["move", "pr", "orders#7", "pushed"]),
            Ok(State::Move {
                tbl: "pr",
                key: "orders#7",
                event: "pushed"
            })
        );
        assert_eq!(parse(&["list"]), Ok(State::List(None)));
        assert_eq!(parse(&["list", "pr"]), Ok(State::List(Some("pr"))));
        assert_eq!(
            parse(&["forget", "pr", "orders#7"]),
            Ok(State::Forget {
                tbl: "pr",
                key: "orders#7"
            })
        );
    }

    #[test]
    fn a_move_in_a_wrong_shape_says_how_a_move_is_written_and_any_other_shape_names_the_words() {
        assert_eq!(parse(&["move", "pr"]), Err(usage(State::MOVE)));
        for rest in [&[][..], &["list", "pr", "more"], &["forget", "pr"]] {
            let line = parse(rest).expect_err("no word of the door").line;
            assert!(
                line.starts_with("usage: prw state move | list [<table>] | moves"),
                "{rest:?}: {line}"
            );
        }
    }
}
