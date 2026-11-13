//! What GitHub says of an account and its repos on one host: who `gh` posts as, whether it can read a repo, where you
//! worked, and every repo you can see. The reasons are cut to one short line, for a settings screen.
use crate::reach::Reach;
use crate::Error;

/// The longest reason these reads give.
const REASON: usize = 160;

/// `why` cut to `REASON` characters.
pub(super) fn brief(why: String) -> String {
    why.chars().take(REASON).collect()
}

/// `error` with the line it carries cut to `REASON` characters: the variant stays what gh's answer was.
pub(super) fn brief_error(error: Error) -> Error {
    match error {
        Error::NoNode(line) => Error::NoNode(brief(line)),
        Error::Gone(line) => Error::Gone(brief(line)),
        Error::NotModified(line) => Error::NotModified(brief(line)),
        Error::Gh(line) => Error::Gh(brief(line)),
        other => other,
    }
}

/// A failed account read: its short reason, and how far the call got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub why: String,
    pub reach: Reach,
}

#[cfg(test)]
#[path = "tests/account.rs"]
mod tests;
