//! What the app does after each check for the way to the merge: asks for reviewers, runs a red check again, starts the
//! check session, merges what is ready. One line in the actions log for each thing it did.
use prw_core::check::Round;
use prw_core::log;
use prw_pr::engine::Ctx;

use crate::{ask, checks, merge};

/// Nothing is merged in a repo this check could not read.
pub(crate) fn run(round: &mut Round) {
    let (state_dir, unread) = (round.state_dir, round.unread());
    let ctx = &mut Ctx::of(round);
    let done = ask::run(ctx, state_dir)
        .and_then(|()| checks::rerun(ctx, state_dir))
        .and_then(|()| checks::sessions(ctx, state_dir))
        .and_then(|()| merge::run(ctx, state_dir, &unread));
    if let Err(why) = done {
        log::action(&format!("merge: {}", why.line));
    }
}
