//! A review pass as a machine: its states (queued, running, paused, ended), its messages and the moves out of each
//! state. They live here, in core, so the PR's crate can name them as a type; the reviews crate registers the table
//! and sends the moves.
use crate::door;
use crate::events;
use crate::session::Kind;
use crate::state::{link, Link, State};
use crate::states;
use crate::store::Connection;
use crate::table::{Owner, StateDef, Who};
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
mod tests {
    use super::*;

    #[test]
    fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
        assert_eq!(crate::state::sound::<Pass>(), Ok(()));
    }
}
