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
pub mod oldguard;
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
mod standing;
mod start;
mod startfault;
mod textpass;
mod ticketprint;
mod time;
mod view;

use prw_core::session::Kind;
use prw_core::states;
use prw_core::table::{build, First, Move, Owner, Registry, StateDef, TableDef, Who};

states!(Pass {
    Queued,
    Running,
    Paused,
    Ended,
});

fn def(state: Pass) -> StateDef {
    let waits = |id, word, owner, limit| StateDef {
        id,
        word,
        owner,
        limit,
        end: false,
    };
    match state {
        Pass::Queued => waits("queued", "Queued", Owner::App, None),
        Pass::Running => waits("running", "Running", Owner::Session(Kind::Review), Some(10)),
        Pass::Paused => waits("paused", "Paused", Owner::App, Some(15)),
        Pass::Ended => StateDef {
            id: "ended",
            word: "Ended",
            owner: Owner::Nobody,
            limit: None,
            end: true,
        },
    }
}

const APP: &[Who] = &[Who::App];
const SESSION: &[Who] = &[Who::Session];
const APP_OR_SESSION: &[Who] = &[Who::App, Who::Session];
const APP_OR_YOU: &[Who] = &[Who::App, Who::You];
const YOU: &[Who] = &[Who::You];

const FIRST: [First<Pass>; 1] = [("queue", Pass::Queued, APP)];

const MOVES: [Move<Pass>; 10] = [
    (Pass::Queued, "start", Pass::Running, APP),
    (Pass::Queued, "drop", Pass::Ended, APP),
    (Pass::Running, "done", Pass::Ended, SESSION),
    (Pass::Running, "stop", Pass::Ended, YOU),
    (Pass::Running, "hung", Pass::Ended, APP),
    (Pass::Running, "pause", Pass::Paused, APP_OR_YOU),
    (Pass::Paused, "resume", Pass::Running, APP_OR_YOU),
    (Pass::Paused, "stop", Pass::Ended, YOU),
    (Pass::Paused, "drop", Pass::Ended, APP),
    (Pass::Ended, "again", Pass::Running, APP_OR_SESSION),
];

pub use endpass::{finish, run as end_pass, waiting as pass_end_waiting, Ask};
/// Your own PRs of the repo get a private review by themselves.
pub fn private_review_on(state_dir: &std::path::Path, repo: &str) -> bool {
    rules::private_on(state_dir, &rules::read(state_dir), repo)
}
/// How many passes started today: Automatic review's count against its daily limit.
pub use limit::today as started_today;
pub use lockqa::command as plan;
pub use view::{background, held_prompt};

pub fn register(registry: &mut Registry) {
    registry.add(table());
}

fn table() -> TableDef {
    build("pass", Pass::ALL, def, &FIRST, &MOVES)
}

#[cfg(test)]
mod tests {
    use super::*;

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
