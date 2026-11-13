//! What GitHub says of an account and its repos on one host: who `gh` posts as, whether it can read a repo, where you
//! worked, and every repo you can see. The reasons are cut to one short line, for a settings screen.
use crate::reach::Reach;

/// The longest reason these reads give.
const REASON: usize = 160;

/// `why` cut to `REASON` characters.
pub(super) fn brief(why: String) -> String {
    why.chars().take(REASON).collect()
}

/// A failed account read: its short reason, and how far the call got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub why: String,
    pub reach: Reach,
}
