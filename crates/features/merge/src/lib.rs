//! What a PR needs to merge. Ask for reviewers: once per PR when prw first sees it with nobody asked, and again after a
//! push whoever's review it lost. Check failing: a red required check runs again once, then the check session (kind
//! check, pr-check) with `prw check-staged` and `prw check-call`; main's own red checks blame no PR. Waits: a mark holds
//! the merge (`prw wait`, `prw unwait`). Merging, owned by the app, with Auto-merge on: approved, green, nothing open
//! on its card, no wait, no change asked. Merged: its branch goes when the page asks.
mod act;
mod ask;
pub mod branch;
pub mod checks;
mod error;
pub mod merge;
pub mod waits;

pub use act::register;
pub use error::Error;
