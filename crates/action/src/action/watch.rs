use super::Parsed;
use prw_types::binary::Binary;
use prw_types::failure::usage;

#[derive(Debug, PartialEq, Eq)]
pub struct Watch<'a> {
    pub id: &'a str,
    pub asks: Parsed<WatchMove<'a>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum WatchMove<'a> {
    Log,
    Note(&'a [&'a str]),
    Tell(&'a [&'a str]),
    Resume,
    Close(&'a [&'a str]),
    Unblock,
    GiveUpRebase,
    Review,
    YourCall(&'a [&'a str]),
}

const USAGE: &str = "{bin} watch log <session or key>, {bin} watch note|tell|close|your-call <session or key> \"<text>\", {bin} watch resume <session>, {bin} watch unblock|give-up-rebase|review <key>";

pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<Watch<'a>> {
    let [word, id, more @ ..] = rest else {
        return Err(usage(Binary::said(USAGE)));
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
        _ => Err(usage(Binary::said(USAGE))),
    };
    Ok(Watch { id, asks })
}

#[cfg(test)]
#[path = "tests/watch.rs"]
mod tests;
