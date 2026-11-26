use prw_core::check::{Place, Round};
use prw_core::github::Github;
use prw_core::log;
use prw_core::table::Registry;
use prw_pr::engine::Ctx;

use crate::ask::Ask;
use crate::checks::Checks;
use crate::merge::Merge;

pub(crate) struct Act;

impl Act {
    fn github() -> Option<Github> {
        Github::find()
            .map_err(|why| log::action(&format!("merge: {why}")))
            .ok()
    }

    pub(crate) fn run(round: &mut Round) {
        let Some(github) = Self::github() else {
            return;
        };
        let unread = round.unread();
        let ctx = &mut Ctx::of(round);
        let checks = Checks::of(&github);
        let done = Ask::run(ctx, &github, &github)
            .and_then(|()| checks.rerun(ctx))
            .and_then(|()| Checks::sessions(ctx))
            .and_then(|()| Merge::of(&github).run(ctx, &unread));
        if let Err(why) = done {
            log::action(&format!("merge: {}", why.line));
        }
    }

    pub(crate) fn base(round: &mut Round) {
        if let Some(github) = Self::github() {
            Checks::of(&github).main(round);
        }
    }
}

pub fn register(registry: &mut Registry) {
    registry.add_step(Place::Base, Act::base);
    registry.add_step(Place::Merge, Act::run);
}
