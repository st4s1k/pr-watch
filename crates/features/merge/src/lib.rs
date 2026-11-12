//! What a PR needs to merge. Ask for reviewers: once per PR when prw first sees it with nobody asked, and again after a
//! push whoever's review it lost. Check failing: a red required check runs again once, then the check session (kind
//! check, pr-check) with `prw check-staged` and `prw check-call`; main's own red checks blame no PR. Waits: a mark holds
//! the merge (`prw wait`, `prw unwait`). Merging, owned by the app, with Auto-merge on: approved, green, nothing open
//! on its card, no wait, no change asked. Merged: its branch goes when the page asks.
mod act;
mod ask;
pub mod branch;
pub mod checks;
pub mod merge;
pub mod waits;

use prw_core::check::Place;
use prw_core::table::Registry;

/// Each base's red checks are noted before the cards are written, and the way to the merge is walked in its turn among
/// the switches.
pub fn register(registry: &mut Registry) {
    registry.add_step(Place::Base, checks::main);
    registry.add_step(Place::Merge, act::run);
}
