//! The words of the judge PR Watch wakes for a stuck session or key, `prw watch <word> <subject> ...`, typed. Each is
//! parsed once, by `Action::parse`. A call in a shape no word of the judge takes parses into the usage line (`Parsed`).
use super::Parsed;
use crate::wire::usage;

/// One word of the judge: the subject it names, a session or a key (a PR or a ticket's step), and the move it asks
/// for. A move in a wrong shape is said after the judge is checked against the subject, so it is parsed apart.
#[derive(Debug, PartialEq, Eq)]
pub struct Watch<'a> {
    pub id: &'a str,
    pub asks: Parsed<WatchMove<'a>>,
}

/// What the judge asks for about a session or a key.
#[derive(Debug, PartialEq, Eq)]
pub enum WatchMove<'a> {
    Log,
    Note(&'a [&'a str]),
    Tell(&'a [&'a str]),
    Resume,
    Close(&'a [&'a str]),
    /// A key: close the session that holds its folder.
    Unblock,
    /// A key: give up the rebase stopped in its folder.
    GiveUpRebase,
    /// A key: one more review pass.
    Review,
    /// A key: send it to Your call, with the why.
    YourCall(&'a [&'a str]),
}

const USAGE: &str = "prw watch log <session or key>, prw watch note|tell|close|your-call <session or key> \"<text>\", prw watch resume <session>, prw watch unblock|give-up-rebase|review <key>";

/// The words after `watch`.
pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<Watch<'a>> {
    let [word, id, more @ ..] = rest else {
        return Err(usage(USAGE));
    };
    let asks = match (*word, more) {
        ("log", []) => Ok(WatchMove::Log),
        ("note", why) if !why.is_empty() => Ok(WatchMove::Note(why)),
        ("tell", text) if !text.is_empty() => Ok(WatchMove::Tell(text)),
        ("resume", []) => Ok(WatchMove::Resume),
        ("close", why) if !why.is_empty() => Ok(WatchMove::Close(why)),
        ("unblock", []) => Ok(WatchMove::Unblock),
        ("give-up-rebase", []) => Ok(WatchMove::GiveUpRebase),
        ("review", []) => Ok(WatchMove::Review),
        ("your-call", why) if !why.is_empty() => Ok(WatchMove::YourCall(why)),
        _ => Err(usage(USAGE)),
    };
    Ok(Watch { id, asks })
}

#[cfg(test)]
#[path = "tests/watch.rs"]
mod tests;
