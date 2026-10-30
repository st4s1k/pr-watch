//! Sessions by job: the state table of a session (starting, working, waiting for an approval, idle, ended), its
//! record in pr-watch.db and its launch.
#![deny(clippy::wildcard_enum_match_arm)]
pub mod launch;
pub mod options;
pub mod record;

use prw_core::states;
use prw_core::table::{build, First, Move, Owner, Registry, StateDef, TableDef, Who};

states!(Session {
    Starting,
    Working,
    WaitsForApproval,
    Idle,
    Ended,
});

fn def(state: Session) -> StateDef {
    let waits = |id, word, owner, limit| StateDef {
        id,
        word,
        owner,
        limit,
        end: false,
    };
    match state {
        Session::Starting => waits("starting", "Starting", Owner::App, Some(10)),
        Session::Working => waits("working", "Working", Owner::Session("its"), None),
        Session::WaitsForApproval => {
            waits("waits_for_approval", "Waits for approval", Owner::You, None)
        }
        Session::Idle => waits("idle", "Idle", Owner::App, Some(30)),
        Session::Ended => StateDef {
            id: "ended",
            word: "Ended",
            owner: Owner::Nobody,
            limit: None,
            end: true,
        },
    }
}

const SESSION: &[Who] = &[Who::Session];
const ENDERS: &[Who] = &[Who::App, Who::Check, Who::You, Who::Session];
const STARTERS: &[Who] = &[Who::App, Who::You];
const RUNNERS: &[Who] = &[Who::App, Who::Check, Who::Session];
const YOU_OR_SESSION: &[Who] = &[Who::You, Who::Session];
const APP_OR_SESSION: &[Who] = &[Who::App, Who::Session];

const FIRST: [First<Session>; 1] = [("start", Session::Starting, STARTERS)];

const MOVES: [Move<Session>; 11] = [
    (Session::Starting, "started", Session::Working, RUNNERS),
    (Session::Starting, "end", Session::Ended, ENDERS),
    (
        Session::Working,
        "needs_approval",
        Session::WaitsForApproval,
        SESSION,
    ),
    (Session::Working, "step_ended", Session::Idle, SESSION),
    (Session::Working, "end", Session::Ended, ENDERS),
    (
        Session::WaitsForApproval,
        "approved",
        Session::Working,
        YOU_OR_SESSION,
    ),
    (Session::WaitsForApproval, "end", Session::Ended, ENDERS),
    (Session::Idle, "prompt", Session::Working, APP_OR_SESSION),
    (Session::Idle, "end", Session::Ended, ENDERS),
    (Session::Ended, "resume", Session::Starting, STARTERS),
    (Session::Starting, "stalled", Session::Ended, SESSION),
];

pub fn register(registry: &mut Registry) {
    registry.add(table());
}

fn table() -> TableDef {
    build("session", Session::ALL, def, &FIRST, &MOVES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_whole() {
        table().check().unwrap();
    }
}
