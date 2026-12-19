use prw_core::config::Settings;
use prw_core::events;
use prw_core::session::Kind;
use prw_core::state::{link, table_of, Link, State};
use prw_core::states;
use prw_core::table::{Limit, Mover, StateDef, TableDef, Who};
use prw_store::registry::Registry;
use prw_types::uncounted;

states!(Session {
    Starting,
    Working,
    WaitsForApproval,
    Idle,
    Ended,
});

events!(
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
        match self {
            Session::Starting => StateDef::waits(
                "starting",
                "Starting",
                Mover::Timer {
                    limit: Limit::send(10, "end"),
                    to: "ended",
                },
            ),
            Session::Working => StateDef::waits(
                "working",
                "Working",
                Mover::Itself {
                    limit: Limit::Wait("it works as long as its task takes"),
                },
            ),
            Session::WaitsForApproval => StateDef::waits(
                "waits_for_approval",
                "Waits for approval",
                Mover::You {
                    press: "approve",
                    limit: Limit::Remind,
                },
            ),
            Session::Idle => StateDef::waits(
                "idle",
                "Idle",
                Mover::Timer {
                    limit: Limit::send(30, "end"),
                    to: "ended",
                },
            ),
            Session::Ended => StateDef::over("ended", "Ended"),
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
            Session::Ended => const { &[link(SessionEvent::Resume, Session::Starting, STARTERS)] },
        }
    }

    fn first() -> &'static [Link<Session>] {
        const { &[link(SessionEvent::Start, Session::Starting, STARTERS)] }
    }
}

impl Session {
    pub fn id(self) -> &'static str {
        State::def(self).id
    }

    fn known(state: &str) -> Option<StateDef> {
        Session::parse(state).map(State::def)
    }

    pub fn overdue(state: &str, since: i64, now: i64, settings: &Settings) -> bool {
        Self::known(state).is_some_and(|known| known.overdue(since, now, settings))
    }

    pub(crate) fn unprompted(kind: Kind) -> Self {
        if kind == Kind::Chat {
            Session::Idle
        } else {
            Session::Working
        }
    }

    pub fn state_word(state: &str) -> String {
        Self::known(state).map_or_else(|| state.to_string(), |known| known.word.to_string())
    }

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
}

#[cfg(test)]
#[path = "tests/session.rs"]
mod tests;
