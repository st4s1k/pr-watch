use prw_core::check::Place;
use prw_core::events;
use prw_core::state::{link, table_of, Link, State};
use prw_core::states;
use prw_core::table::{Owner, Registry, StateDef, TableDef, Who};

states!(Session {
    Starting,
    Working,
    WaitsForApproval,
    Idle,
    Ended,
});

events!(
    /// A session's messages: every word the `session` table holds as an event.
    SessionEvent {
        Start = "start",
        Started = "started",
        End = "end",
        Stalled = "stalled",
        NeedsApproval = "needs_approval",
        StepEnded = "step_ended",
        Approved = "approved",
        Prompt = "prompt",
        Resume = "resume",
    }
);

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
        Session::Working => waits("working", "Working", Owner::Itself, None),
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

const SESSION: &[Who] = &[Who::ANY_SESSION];
const ENDERS: &[Who] = &[Who::App, Who::Check, Who::You, Who::ANY_SESSION];
const STARTERS: &[Who] = &[Who::App, Who::You];
const RUNNERS: &[Who] = &[Who::App, Who::Check, Who::ANY_SESSION];
const YOU_OR_SESSION: &[Who] = &[Who::You, Who::ANY_SESSION];
const APP_OR_SESSION: &[Who] = &[Who::App, Who::ANY_SESSION];

impl State for Session {
    type Event = SessionEvent;
    const TABLE: &'static str = "session";
    const ALL: &'static [Session] = Session::ALL;

    fn def(self) -> StateDef {
        def(self)
    }

    fn links(self) -> &'static [Link<Session>] {
        match self {
            Session::Starting => {
                const {
                    &[
                        link(SessionEvent::Started, Session::Working, RUNNERS),
                        link(SessionEvent::End, Session::Ended, ENDERS),
                        link(SessionEvent::Stalled, Session::Ended, SESSION),
                    ]
                }
            }
            Session::Working => {
                const {
                    &[
                        link(
                            SessionEvent::NeedsApproval,
                            Session::WaitsForApproval,
                            SESSION,
                        ),
                        link(SessionEvent::StepEnded, Session::Idle, SESSION),
                        link(SessionEvent::End, Session::Ended, ENDERS),
                    ]
                }
            }
            Session::WaitsForApproval => {
                const {
                    &[
                        link(SessionEvent::Approved, Session::Working, YOU_OR_SESSION),
                        link(SessionEvent::End, Session::Ended, ENDERS),
                    ]
                }
            }
            Session::Idle => {
                const {
                    &[
                        link(SessionEvent::Prompt, Session::Working, APP_OR_SESSION),
                        link(SessionEvent::End, Session::Ended, ENDERS),
                    ]
                }
            }
            // a session that ended is taken up again under its id
            Session::Ended => const { &[link(SessionEvent::Resume, Session::Starting, STARTERS)] },
        }
    }

    fn first() -> &'static [Link<Session>] {
        const { &[link(SessionEvent::Start, Session::Starting, STARTERS)] }
    }
}

impl Session {
    /// The word the db keeps for a state.
    pub fn id(self) -> &'static str {
        def(self).id
    }
}

/// What the table says of the state a stored word names; none for a word that names no state.
fn known(state: &str) -> Option<StateDef> {
    Session::parse(state).map(def)
}

/// True when a session in `state` since `since` has lasted past that state's time at `now` (Starting 10 minutes,
/// Idle 30): it is closed. An unknown state is never overdue.
pub fn overdue(state: &str, since: i64, now: i64) -> bool {
    known(state).is_some_and(|known| known.overdue(since, now))
}

/// The word a state shows: "Working", "Idle"; an unknown state is its own word.
pub fn state_word(state: &str) -> String {
    known(state).map_or_else(|| state.to_string(), |known| known.word.to_string())
}

/// When a session in `state` since `since` is closed for lasting too long; none for a state that waits as long as it
/// takes (or one nobody knows).
pub fn closes_at(state: &str, since: i64) -> Option<i64> {
    known(state)
        .and_then(|known| known.limit)
        .map(|minutes| since + i64::from(minutes) * 60)
}

pub fn register(registry: &mut Registry) {
    registry.add(table());
    registry.add_step(Place::After, crate::rogue::check);
    registry.add_step(Place::After, crate::usage::keep_series);
}

fn table() -> TableDef {
    table_of::<Session>()
}

#[cfg(test)]
#[path = "tests/session.rs"]
mod tests;
