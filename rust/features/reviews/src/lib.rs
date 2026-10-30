//! The state table of a review pass: queued, running, paused, ended.
#![deny(clippy::wildcard_enum_match_arm)]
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
        Pass::Queued => waits("queued", "Queued", Owner::App, Some(10)),
        Pass::Running => waits("running", "Running", Owner::Session("review"), Some(10)),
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

const FIRST: [First<Pass>; 1] = [("queue", Pass::Queued, APP)];

const MOVES: [Move<Pass>; 7] = [
    (Pass::Queued, "start", Pass::Running, APP),
    (Pass::Queued, "drop", Pass::Ended, APP),
    (Pass::Running, "done", Pass::Ended, SESSION),
    (Pass::Running, "pause", Pass::Paused, APP),
    (Pass::Paused, "resume", Pass::Running, APP),
    (Pass::Paused, "drop", Pass::Ended, APP),
    (Pass::Ended, "again", Pass::Running, APP_OR_SESSION),
];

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
}
