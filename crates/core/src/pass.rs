//! A review pass as a machine: its states (queued, running, paused, ended), its messages and the moves out of each
//! state. They live here, in core, so the PR's crate can name them as a type; the reviews crate registers the table
//! and sends the moves.
use crate::door;
use crate::events;
use crate::session::Kind;
use crate::state::{link, Link, State};
use crate::states;
use crate::store::Connection;
use crate::table::{Limit, Minutes, Owner, StateDef, Then, Who};
use crate::wire::Failure;

states!(Pass {
    Queued,
    Running,
    Paused,
    Ended,
});

events!(
    /// A pass's messages: every word the `pass` table holds as an event.
    PassEvent {
        Queue = "queue",
        Start = "start",
        Drop = "drop",
        Done = "done",
        Stop = "stop",
        Hung = "hung",
        Pause = "pause",
        Resume = "resume",
        Again = "again",
    }
);

/// The step of a review pass that posts the comments.
pub const COMMENTS: usize = 5;
/// A private review puts nothing on GitHub: it skips the lock, the comments and the verdict.
pub const PRIVATE: [(usize, &str); 3] = [
    (1, "a private review: no lock on GitHub"),
    (COMMENTS, "a private review: its findings show on My PRs"),
    (6, "a private review: no verdict on GitHub"),
];

impl Pass {
    /// The key's review pass as kept, if it has one.
    pub fn kept(conn: &Connection, key: &str) -> Result<Option<Pass>, Failure> {
        Ok(door::read(conn, Pass::TABLE, key)?.and_then(|kept| Pass::parse(&kept.state)))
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
        limit: Some(limit),
        end: false,
    };
    match state {
        Pass::Queued => waits(
            "queued",
            "Queued",
            Owner::App,
            Limit::Wait("a worker is free"),
        ),
        // one number: Late and ended at `auto_review.session_minutes`
        Pass::Running => waits(
            "running",
            "Running",
            Owner::Session(Kind::Review),
            Limit::After {
                minutes: Minutes::Setting(|settings| settings.session_minutes()),
                then: Then::Send("hung"),
            },
        ),
        Pass::Paused => waits("paused", "Paused", Owner::App, Limit::reread(15)),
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
const SESSION: &[Who] = &[Who::ANY_SESSION];
const APP_OR_SESSION: &[Who] = &[Who::App, Who::ANY_SESSION];
const APP_OR_YOU: &[Who] = &[Who::App, Who::You];
const YOU: &[Who] = &[Who::You];

impl State for Pass {
    type Event = PassEvent;
    const TABLE: &'static str = "pass";
    const ALL: &'static [Pass] = Pass::ALL;

    fn def(self) -> StateDef {
        def(self)
    }

    fn links(self) -> &'static [Link<Pass>] {
        match self {
            Pass::Queued => {
                const {
                    &[
                        link(PassEvent::Start, Pass::Running, APP),
                        link(PassEvent::Drop, Pass::Ended, APP),
                    ]
                }
            }
            Pass::Running => {
                const {
                    &[
                        link(PassEvent::Done, Pass::Ended, SESSION),
                        link(PassEvent::Stop, Pass::Ended, YOU),
                        link(PassEvent::Hung, Pass::Ended, APP),
                        link(PassEvent::Pause, Pass::Paused, APP_OR_YOU),
                    ]
                }
            }
            Pass::Paused => {
                const {
                    &[
                        link(PassEvent::Resume, Pass::Running, APP_OR_YOU),
                        link(PassEvent::Stop, Pass::Ended, YOU),
                        link(PassEvent::Drop, Pass::Ended, APP),
                    ]
                }
            }
            // a pass that ended runs again for the same key
            Pass::Ended => const { &[link(PassEvent::Again, Pass::Running, APP_OR_SESSION)] },
        }
    }

    fn first() -> &'static [Link<Pass>] {
        const { &[link(PassEvent::Queue, Pass::Queued, APP)] }
    }
}

#[cfg(test)]
#[path = "tests/pass.rs"]
mod tests;
