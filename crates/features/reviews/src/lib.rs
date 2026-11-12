//! A review pass: its state table (queued, running, paused, ended), when passes start and in what order. The queue's
//! presses (`press`) are the page's Review now, Stop, Pause and the rest; `act` is what the app does after each check.
#![deny(clippy::wildcard_enum_match_arm)]
pub mod act;
pub mod approve;
mod bestfix;
mod busy;
pub mod checkspass;
mod claim;
mod closes;
pub mod conflictpass;
mod criteria;
mod endpass;
mod findings;
pub mod firstlook;
mod goon;
mod holds;
mod hung;
pub use prw_settings::level;
#[cfg(test)]
mod fixedwords;
mod lacking;
mod limit;
mod lock;
mod lockbody;
mod lockleft;
mod lockqa;
mod lockrows;
pub mod mark;
pub mod mine;
mod netcut;
mod oldguard;
mod pass;
mod passsteps;
mod plan;
pub mod press;
mod queue;
mod recheck;
mod refschange;
pub mod reported;
mod rules;
pub mod runs;
mod screen;
pub mod session;
pub mod settle;
mod short;
mod shortlook;
mod shortpost;
pub mod standing;
mod start;
mod startfault;
mod textpass;
mod ticketprint;
mod time;
mod view;
mod wrongs;

use prw_core::check::Place;
use prw_core::pass::Pass;
use prw_core::state::table_of;
use prw_core::statedir::StateDir;
use prw_core::table::{Registry, TableDef};

pub use endpass::{finish, run as end_pass, waiting as pass_end_waiting, Ask};
/// Your own PRs of the repo get a private review by themselves.
pub fn private_review_on(state_dir: &StateDir, repo: &str) -> bool {
    rules::private_on(state_dir, &rules::read(state_dir), repo)
}
/// How many passes started today: Automatic review's count against its daily limit.
pub use limit::today as started_today;
pub use lockqa::command as plan;
pub use view::{background, held_prompt};

pub fn register(registry: &mut Registry) {
    registry.add(table());
    registry.add_step(Place::Cards, oldguard::sweep);
    registry.add_step(Place::Reviews, act::run);
}

fn table() -> TableDef {
    table_of::<Pass>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use prw_core::pass::def;

    #[test]
    fn the_table_is_whole() {
        table().check().unwrap();
    }

    #[test]
    fn the_pass_limits() {
        let limit = |state| def(state).limit;
        assert_eq!(
            limit(Pass::Queued),
            None,
            "a queued pass may wait for a hold"
        );
        assert_eq!(limit(Pass::Running), Some(10));
        assert_eq!(limit(Pass::Paused), Some(15));
    }
}
