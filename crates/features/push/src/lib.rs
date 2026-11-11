//! Pushing, owned by the app: the fixes a session staged are folded into the PR's one commit and pushed with a lease
//! on the head its owner read; a lost lease pushes nothing and the PR goes back to In review. The replies the session
//! wrote are posted in their threads after the push, and its note as one comment in the conversation. A PR's worktree
//! is the place the fix is made, and it goes once the PR ended and no session runs there. No session pushes: it stages
//! and says "fixes staged".
pub mod act;
pub mod checkout;
pub mod fixes;
pub mod lease;
pub mod local;
pub mod nopush;
pub mod note;
pub mod post;
pub mod predit;
mod push;
pub mod reply;
mod reread;
pub mod stopped;
mod told;
pub mod waiting;

use prw_core::wire::{refused, Failure};

/// A PR's number from a word's argument.
pub fn number(word: &str) -> Result<u64, Failure> {
    word.trim_start_matches('#')
        .parse()
        .map_err(|_| refused(format!("{word} is not a PR number")))
}
