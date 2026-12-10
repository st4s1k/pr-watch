use super::Parsed;
use prw_types::binary::Binary;
use prw_types::failure::usage;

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

const USAGE: &str = "usage: {bin} state pictures | done <key> <outcome> --job <id> | job <key> <job> take|give | change <key> | item <pr> <item> <event> --by <who> | items <pr>";

pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Option<Parsed<Flow<'a>>> {
    Some(Ok(match rest {
        ["pictures"] => Flow::Pictures,
        ["done", key, outcome] => Flow::Done { key, outcome },
        ["job", key, id, verb] => Flow::Job { key, id, verb },
        ["change", key] => Flow::Change(key),
        ["item", pr, item, event] => Flow::Item { pr, item, event },
        ["items", pr] => Flow::Items(pr),
        ["pictures" | "done" | "job" | "change" | "item" | "items", ..] => {
            return Some(Err(usage(Binary::said(USAGE))))
        }
        _ => return None,
    }))
}

#[cfg(test)]
#[path = "tests/flow.rs"]
mod tests;
