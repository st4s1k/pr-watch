use super::Parsed;
use prw_types::binary::Binary;
use prw_types::failure::usage;

#[derive(Debug, PartialEq, Eq)]
pub enum State<'a> {
    Move {
        tbl: &'a str,
        key: &'a str,
        event: &'a str,
    },
    List(Option<&'a str>),
    Moves,
    Forget {
        tbl: &'a str,
        key: &'a str,
    },
}

impl State<'_> {
    pub const MOVE: &'static str = "usage: {bin} state move <table> <key> <event> --by <you|app|check|session:id> [--version <n>] [--why <text>]";
}

pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<State<'a>> {
    match rest {
        ["move", tbl, key, event] => Ok(State::Move { tbl, key, event }),
        ["move", ..] => Err(usage(Binary::said(State::MOVE))),
        ["list"] => Ok(State::List(None)),
        ["list", tbl] => Ok(State::List(Some(tbl))),
        ["moves"] => Ok(State::Moves),
        ["forget", tbl, key] => Ok(State::Forget { tbl, key }),
        _ => Err(usage(Binary::said(
            "usage: {bin} state move | list [<table>] | moves [--since <day>] | forget <table> <key> | pictures | done | job | change | item | items",
        ))),
    }
}

#[cfg(test)]
#[path = "tests/state.rs"]
mod tests;
