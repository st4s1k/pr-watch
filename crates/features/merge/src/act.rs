use prw_core::check::{Place, Round};
use prw_core::log;
use prw_core::table::Registry;
use prw_pr::engine::Ctx;

use crate::ask::Ask;
use crate::checks::Checks;
use crate::merge::Merge;

pub(crate) struct Act;

impl Act {
    pub(crate) fn run(round: &mut Round) {
        let unread = round.unread();
        let ctx = &mut Ctx::of(round);
        let done = Ask::run(ctx)
            .and_then(|()| Checks::rerun(ctx))
            .and_then(|()| Checks::sessions(ctx))
            .and_then(|()| Merge::run(ctx, &unread));
        if let Err(why) = done {
            log::action(&format!("merge: {}", why.line));
        }
    }
}

pub fn register(registry: &mut Registry) {
    registry.add_step(Place::Base, Checks::main);
    registry.add_step(Place::Merge, Act::run);
}
