//! What the app does after each check for the way to the merge: asks for reviewers, runs a red check again, starts the
//! check session, merges what is ready. One line in the actions log for each thing it did.
use std::path::Path;

use prw_core::log;
use prw_pr::engine::Ctx;

use crate::{ask, checks, merge};

/// `unread`: the repos this check could not read; nothing is merged there.
pub fn run(ctx: &mut Ctx, state_dir: &Path, unread: &[String]) {
    let done = ask::run(ctx, state_dir)
        .and_then(|()| checks::rerun(ctx, state_dir))
        .and_then(|()| checks::sessions(ctx, state_dir))
        .and_then(|()| merge::run(ctx, state_dir, unread));
    if let Err(why) = done {
        log::action(&format!("merge: {}", why.line));
    }
}
