use prw_core::check::Place;
use prw_core::config::Settings;
use prw_core::events;
use prw_core::state::{link, table_of, Link, State};
use prw_core::states;
use prw_core::table::{Limit, Owner, Registry, StateDef, TableDef, Who};
use prw_core::uncounted;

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
        End = "end",
        NeedsApproval = "needs_approval",
        StepEnded = "step_ended",
        Approved = "approved",
        Prompt = "prompt",
        Resume = "resume",
    }
);

const SESSION: &[Who] = &[Who::ANY_SESSION];
const ENDERS: &[Who] = &[Who::App, Who::Check, Who::You, Who::ANY_SESSION];
const STARTERS: &[Who] = &[Who::App, Who::You];
const YOU_OR_SESSION: &[Who] = &[Who::You, Who::ANY_SESSION];
const APP_OR_SESSION: &[Who] = &[Who::App, Who::ANY_SESSION];

impl State for Session {
    type Event = SessionEvent;
    const TABLE: &'static str = "session";
    const ALL: &'static [Session] = Session::ALL;

    fn def(self) -> StateDef {
        let waits = |id, word, owner, limit| StateDef {
            id,
            word,
            owner,
            limit: Some(limit),
            end: false,
        };
        match self {
            Session::Starting => waits("starting", "Starting", Owner::App, Limit::send(10, "end")),
            Session::Working => waits(
                "working",
                "Working",
                Owner::Itself,
                Limit::Wait("it works as long as its task takes"),
            ),
            Session::WaitsForApproval => waits(
                "waits_for_approval",
                "Waits for approval",
                Owner::You,
                Limit::Remind,
            ),
            Session::Idle => waits("idle", "Idle", Owner::App, Limit::send(30, "end")),
            Session::Ended => StateDef {
                id: "ended",
                word: "Ended",
                owner: Owner::Nobody,
                limit: None,
                end: true,
            },
        }
    }

    fn links(self) -> &'static [Link<Session>] {
        match self {
            Session::Starting => {
                const {
                    &[
                        link(SessionEvent::Prompt, Session::Working, SESSION),
                        link(SessionEvent::StepEnded, Session::Idle, SESSION),
                        link(
                            SessionEvent::NeedsApproval,
                            Session::WaitsForApproval,
                            SESSION,
                        ),
                        link(SessionEvent::End, Session::Ended, ENDERS),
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
        State::def(self).id
    }

    /// What the table says of the state a stored word names; none for a word that names no state.
    fn known(state: &str) -> Option<StateDef> {
        Session::parse(state).map(State::def)
    }

    /// True when a session in `state` since `since` has lasted past that state's time at `now` (Starting 10 awake
    /// minutes, Idle 30): it is closed. An unknown state is never overdue.
    pub fn overdue(state: &str, since: i64, now: i64, settings: &Settings) -> bool {
        Self::known(state).is_some_and(|known| known.overdue(since, now, settings))
    }

    /// The word a state shows: "Working", "Idle"; an unknown state is its own word.
    pub fn state_word(state: &str) -> String {
        Self::known(state).map_or_else(|| state.to_string(), |known| known.word.to_string())
    }

    /// When a session in `state` since `since` is closed for lasting too long; none for a state that waits as long as it
    /// takes (or one nobody knows). The time asleep or paused between `since` and `now` is not counted.
    pub fn closes_at(state: &str, since: i64, now: i64, settings: &Settings) -> Option<i64> {
        Self::known(state)
            .and_then(|known| known.minutes(settings))
            .map(|minutes| since + i64::from(minutes) * 60 + uncounted::since(since, now))
    }

    fn table() -> TableDef {
        table_of::<Session>()
    }
}

pub fn register(registry: &mut Registry) {
    registry.add(Session::table());
    registry.add_step(Place::After, crate::rogue::Rogue::check);
    registry.add_step(Place::After, crate::usage::SessionUsage::keep_series);
}

#[cfg(test)]
#[path = "tests/session.rs"]
mod tests;
