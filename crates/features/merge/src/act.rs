//! What the app does after each check for the way to the merge: asks for reviewers, runs a red check again, starts the
//! check session, merges what is ready. One line in the actions log for each thing it did.
use prw_core::check::{Place, Round};
use prw_core::log;
use prw_core::table::Registry;
use prw_pr::engine::Ctx;

use crate::{ask, checks, merge};

/// Nothing is merged in a repo this check could not read.
pub(crate) fn run(round: &mut Round) {
    let unread = round.unread();
    let ctx = &mut Ctx::of(round);
    let done = ask::run(ctx)
        .and_then(|()| checks::rerun(ctx))
        .and_then(|()| checks::sessions(ctx))
        .and_then(|()| merge::run(ctx, &unread));
    if let Err(why) = done {
        log::action(&format!("merge: {}", why.line));
    }
}

/// Each base's red checks are noted before the cards are written, and the way to the merge is walked in its turn among
/// the switches.
pub fn register(registry: &mut Registry) {
    registry.add_step(Place::Base, checks::main);
    registry.add_step(Place::Merge, run);
}
