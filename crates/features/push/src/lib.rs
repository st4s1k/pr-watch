//! Pushing, owned by the app: the fixes a session staged are folded into the PR's one commit and pushed with a lease
//! on the head its owner read; a lost lease pushes nothing and the PR goes back to In review. The replies the session
//! wrote are posted in their threads after the push, and its note as one comment in the conversation. A PR's worktree
//! is the place the fix is made, and it goes once the PR ended and no session runs there. No session pushes: it stages
//! and says "fixes staged".
pub mod act;
pub mod checkout;
pub mod fixes;
pub mod hide;
pub mod lease;
pub mod local;
mod nopush;
pub mod note;
pub mod post;
mod push;
pub mod reply;
mod reread;
mod told;
pub mod waiting;

use prw_core::wire::{refused, Failure};

/// A PR's key, `<repo>#<number>`.
pub fn key_of(repo: &str, number: u64) -> String {
    format!("{repo}#{number}")
}

/// The repo's short name and the number of a key.
pub fn split(key: &str) -> Result<(&str, u64), Failure> {
    key.split_once('#')
        .and_then(|(repo, number)| Some((repo, number.parse().ok()?)))
        .ok_or_else(|| refused(format!("{key} is not a PR (repo#number)")))
}

/// Check that a word names a PR as a key (`repo#number`).
pub fn key_of_word(key: &str) -> Result<(), Failure> {
    split(key).map(|_| ())
}

/// A PR's number from a word's argument.
pub fn number(word: &str) -> Result<u64, Failure> {
    word.trim_start_matches('#')
        .parse()
        .map_err(|_| refused(format!("{word} is not a PR number")))
}
