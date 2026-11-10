//! The states of a review pass: queued, running, paused, ended. They live here, in core, so the PR's crate can name
//! them as a type (the reviews crate owns the table and the moves).
use crate::session::Kind;
use crate::states;
use crate::table::{Owner, StateDef};

states!(Pass {
    Queued,
    Running,
    Paused,
    Ended,
});

impl Pass {
    /// The state a db word names, if it names one.
    pub fn parse(id: &str) -> Option<Pass> {
        Pass::ALL.iter().copied().find(|state| def(*state).id == id)
    }

    /// Whether the pass is coming: queued, running or paused.
    pub fn is_coming(self) -> bool {
        match self {
            Pass::Queued | Pass::Running | Pass::Paused => true,
            Pass::Ended => false,
        }
    }
}

pub fn def(state: Pass) -> StateDef {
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
