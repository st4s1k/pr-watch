//! The words of a PR's flow, `prw state pictures | done | job | change | item | items`, typed. Each is parsed once,
//! by `Action::parse`. A word of the flow in a shape it does not take parses into the usage line (`Parsed`).
use super::Parsed;
use crate::wire::usage;

/// A word of a PR's flow.
#[derive(Debug, PartialEq, Eq)]
pub enum Flow<'a> {
    Pictures,
    Done {
        key: &'a str,
        outcome: &'a str,
    },
    Job {
        key: &'a str,
        id: &'a str,
        verb: &'a str,
    },
    Change(&'a str),
    Item {
        pr: &'a str,
        item: &'a str,
        event: &'a str,
    },
    Items(&'a str),
}

const USAGE: &str = "usage: prw state pictures | done <key> <outcome> --job <id> | job <key> <job> take|give | change <key> | item <pr> <item> <event> --by <who> | items <pr>";

/// The words after `state`: none when the first is no word of the flow.
pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Option<Parsed<Flow<'a>>> {
    Some(Ok(match rest {
        ["pictures"] => Flow::Pictures,
        ["done", key, outcome] => Flow::Done { key, outcome },
        ["job", key, id, verb] => Flow::Job { key, id, verb },
        ["change", key] => Flow::Change(key),
        ["item", pr, item, event] => Flow::Item { pr, item, event },
        ["items", pr] => Flow::Items(pr),
        ["pictures" | "done" | "job" | "change" | "item" | "items", ..] => {
            return Some(Err(usage(USAGE)))
        }
        _ => return None,
    }))
}

#[cfg(test)]
#[path = "tests/flow.rs"]
mod tests;
