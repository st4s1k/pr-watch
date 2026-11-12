//! Sessions by job: the state table of a session (starting, working, waiting for an approval, idle, ended), its
//! record in pr-watch.db and its launch.
#![deny(clippy::wildcard_enum_match_arm)]
pub mod did;
mod doing;
pub mod end;
pub mod event;
pub mod images;
pub mod judge;
pub mod keepgoing;
pub mod keys;
pub mod launch;
pub mod listed;
pub mod messenger;
pub mod mine;
pub mod now;
pub mod options;
mod owed;
pub mod owner;
pub mod page;
pub mod pulled;
pub mod pulse;
pub mod record;
mod rogue;
pub mod signs;
pub mod story;
pub mod tail;
pub mod tell;
pub mod usage;
pub mod view;
pub mod watch;
pub mod watchlog;
pub mod worked;
pub mod yours;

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
    registry.add_step(Place::After, rogue::check);
    registry.add_step(Place::After, usage::keep_series);
}

fn table() -> TableDef {
    table_of::<Session>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
        assert_eq!(prw_core::state::sound::<Session>(), Ok(()));
    }

    #[test]
    fn the_table_is_whole() {
        table().check().unwrap();
    }

    #[test]
    fn a_state_past_its_time_is_overdue_and_one_without_a_time_never_is() {
        let minutes = |count: i64| count * 60;
        assert!(
            !overdue("idle", 0, minutes(30)),
            "the limit itself is not past it"
        );
        assert!(overdue("idle", 0, minutes(30) + 1));
        assert!(!overdue("starting", 0, minutes(10)));
        assert!(overdue("starting", 0, minutes(10) + 1));
        for waits_long in ["working", "waits_for_approval", "ended", "unheard-of"] {
            assert!(!overdue(waits_long, 0, minutes(60 * 24)), "{waits_long}");
        }
    }
}
