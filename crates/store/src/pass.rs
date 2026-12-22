use crate::door;
use crate::store::AsRx;
use prw_core::events;
use prw_core::session::Kind;
use prw_core::state::{link, Link, State};
use prw_core::states;
use prw_core::table::{Limit, Minutes, Mover, Owner, StateDef, Then, Who};
use prw_types::failure::{refused, Failure};

states!(Pass {
    Queued,
    Running,
    Paused,
    Ending,
    Ended,
});

events!(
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
        End = "end",
        Take = "take",
        LockOff = "lock-off",
        Verdict = "verdict",
        Note = "note",
        Mark = "mark",
        Fail = "fail",
    }
);

pub const COMMENTS: usize = 5;
pub const PRIVATE: [(usize, &str); 3] = [
    (1, "a private review: no lock on GitHub"),
    (COMMENTS, "a private review: its findings show on My PRs"),
    (6, "a private review: no verdict on GitHub"),
];

impl Pass {
    pub fn kept(conn: &impl AsRx, key: &str) -> Result<Option<Pass>, Failure> {
        let Some(kept) = door::Kept::read(conn, Pass::TABLE, key)? else {
            return Ok(None);
        };
        Pass::parse(&kept.state).map(Some).ok_or_else(|| {
            refused(format!(
                "its review is in {}, no state of a review",
                kept.state
            ))
        })
    }

    pub fn is_coming(self) -> bool {
        match self {
            Pass::Queued | Pass::Running | Pass::Paused | Pass::Ending => true,
            Pass::Ended => false,
        }
    }

    pub fn works_on_the_head(self) -> bool {
        match self {
            Pass::Running | Pass::Ending => true,
            Pass::Queued | Pass::Paused | Pass::Ended => false,
        }
    }

    pub fn is_active(conn: &impl AsRx, key: &str) -> Result<bool, Failure> {
        Ok(Self::kept(conn, key)?.is_some_and(Self::is_coming))
    }
}

pub fn def(state: Pass) -> StateDef {
    match state {
        Pass::Queued => StateDef::waits(
            "queued",
            "Queued",
            Mover::Check {
                owner: Owner::App,
                fact: "worker_free",
                limit: Limit::Wait("a worker is free"),
            },
        ),
        Pass::Running => StateDef::waits(
            "running",
            "Running",
            Mover::Session {
                kind: Kind::Review,
                limit: Limit::After {
                    minutes: Minutes::Setting(prw_core::config::Settings::session_minutes),
                    then: Then::Send("hung"),
                },
                to: "ended",
            },
        ),
        Pass::Paused => StateDef::waits(
            "paused",
            "Paused",
            Mover::Timer {
                limit: Limit::reread(15, "drop"),
                to: "ended",
            },
        ),
        Pass::Ending => StateDef::waits(
            "ending",
            "Ending",
            Mover::Check {
                owner: Owner::App,
                fact: "effects_landed",
                limit: Limit::Wait("its effects land"),
            },
        ),
        Pass::Ended => StateDef::over("ended", "Ended"),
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
                        link(PassEvent::End, Pass::Ending, SESSION),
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
                        link(PassEvent::End, Pass::Ending, SESSION),
                    ]
                }
            }
            Pass::Paused => {
                const {
                    &[
                        link(PassEvent::Resume, Pass::Running, APP_OR_YOU),
                        link(PassEvent::Stop, Pass::Ended, YOU),
                        link(PassEvent::Hung, Pass::Ended, APP),
                        link(PassEvent::Drop, Pass::Ended, APP),
                        link(PassEvent::End, Pass::Ending, SESSION),
                    ]
                }
            }
            Pass::Ending => {
                const {
                    &[
                        link(PassEvent::Take, Pass::Ending, APP).quiet(),
                        link(PassEvent::LockOff, Pass::Ending, APP).quiet(),
                        link(PassEvent::Verdict, Pass::Ending, APP).quiet(),
                        link(PassEvent::Note, Pass::Ending, APP).quiet(),
                        link(PassEvent::Mark, Pass::Ending, APP).quiet(),
                        link(PassEvent::Fail, Pass::Ending, APP).quiet(),
                        link(PassEvent::End, Pass::Ending, SESSION).quiet(),
                        link(PassEvent::Stop, Pass::Ended, YOU),
                        link(PassEvent::Done, Pass::Ended, APP),
                    ]
                }
            }
            Pass::Ended => {
                const {
                    &[
                        link(PassEvent::Again, Pass::Running, APP_OR_SESSION),
                        link(PassEvent::End, Pass::Ending, SESSION),
                    ]
                }
            }
        }
    }

    fn first() -> &'static [Link<Pass>] {
        const {
            &[
                link(PassEvent::Queue, Pass::Queued, APP),
                link(PassEvent::End, Pass::Ending, SESSION),
            ]
        }
    }
}

#[cfg(test)]
#[path = "tests/pass.rs"]
mod tests;
