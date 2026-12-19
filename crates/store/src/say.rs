use crate::door::{Call, Kept, Sent};
use crate::registry::Registry;
use crate::store::{AsRx, Db, Tx};
use prw_core::events;
use prw_core::state::{link, table_of, Link, State};
use prw_core::states;
use prw_core::table::{Limit, Mover, Owner, StateDef, TableDef, Who};
use prw_types::failure::Failure;

states!(Say {
    Written,
    Due,
    Sending,
    Unsure,
    Posted,
    Dropped,
});

events!(
    SayEvent {
        Write = "write",
        Due = "due",
        Claim = "claim",
        Done = "done",
        Already = "already",
        Unsure = "unsure",
        Unreached = "unreached",
        Held = "held",
        Refused = "refused",
        Drop = "drop",
        PrEnded = "pr_ended",
        Stuck = "stuck",
    }
);

const REPLY_MARK: &str = "<!-- pr-watch:reply:";
pub(crate) const NOTE_SUFFIX: &str = "/note";

const SENDING_MINUTES: u32 = 10;

const APP: &[Who] = &[Who::App];
const SESSION_OR_APP: &[Who] = &[Who::ANY_SESSION, Who::App];
const ANY_POSTER: &[Who] = &[Who::App, Who::You, Who::ANY_SESSION];
const APP_OR_CHECK: &[Who] = &[Who::App, Who::Check];

impl Say {
    pub fn kept(conn: &impl AsRx, key: &str) -> Result<Option<Say>, Failure> {
        Ok(Kept::read(conn, Say::TABLE, key)?.and_then(|kept| Say::parse(&kept.state)))
    }

    pub fn reply_key(pr: &str, id: i64) -> String {
        format!("{pr}/reply/{id}")
    }

    pub fn note_key(pr: &str) -> String {
        format!("{pr}{NOTE_SUFFIX}")
    }

    pub fn marker(id: i64) -> String {
        format!("{REPLY_MARK}{id} -->")
    }

    pub fn is_reply_marked(body: &str) -> bool {
        body.contains(REPLY_MARK)
    }

    pub fn unmarked(body: &str) -> String {
        if !Say::is_reply_marked(body) {
            return body.to_string();
        }
        body.lines()
            .filter(|line| !line.trim_start().starts_with(REPLY_MARK))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn is_open(self) -> bool {
        !self.def().end
    }

    pub fn id(self) -> &'static str {
        self.def().id
    }
}

impl State for Say {
    type Event = SayEvent;
    const TABLE: &'static str = "say";
    const ALL: &'static [Say] = Say::ALL;

    fn def(self) -> StateDef {
        match self {
            Say::Written => StateDef::waits(
                "written",
                "Written",
                Mover::Check {
                    owner: Owner::App,
                    fact: "push_or_check",
                    limit: Limit::Wait("the push or the check makes it due"),
                },
            ),
            Say::Due => StateDef::waits(
                "due",
                "Due",
                Mover::Check {
                    owner: Owner::App,
                    fact: "check_posts",
                    limit: Limit::Wait("the check posts it"),
                },
            ),
            Say::Sending => StateDef::waits(
                "sending",
                "Sending",
                Mover::Timer {
                    limit: Limit::send(SENDING_MINUTES, "stuck"),
                    to: "unsure",
                },
            ),
            Say::Unsure => StateDef::waits(
                "unsure",
                "Unsure",
                Mover::Check {
                    owner: Owner::App,
                    fact: "check_reads_github",
                    limit: Limit::Wait("the check reads it, then posts"),
                },
            ),
            Say::Posted => StateDef::over("posted", "Posted"),
            Say::Dropped => StateDef::over("dropped", "Dropped"),
        }
    }

    fn links(self) -> &'static [Link<Say>] {
        match self {
            Say::Written => const { &[link(SayEvent::Due, Say::Due, APP)] },
            Say::Due | Say::Unsure => const { &[link(SayEvent::Claim, Say::Sending, ANY_POSTER)] },
            Say::Sending => {
                const {
                    &[
                        link(SayEvent::Done, Say::Posted, ANY_POSTER),
                        link(SayEvent::Already, Say::Posted, ANY_POSTER),
                        link(SayEvent::Unsure, Say::Unsure, ANY_POSTER),
                        link(SayEvent::Unreached, Say::Due, ANY_POSTER),
                        link(SayEvent::Held, Say::Due, ANY_POSTER),
                        link(SayEvent::Refused, Say::Dropped, ANY_POSTER),
                        link(SayEvent::Stuck, Say::Unsure, APP_OR_CHECK),
                    ]
                }
            }
            Say::Posted | Say::Dropped => {
                const { &[link(SayEvent::Write, Say::Written, SESSION_OR_APP)] }
            }
        }
    }

    fn first() -> &'static [Link<Say>] {
        const { &[link(SayEvent::Write, Say::Written, SESSION_OR_APP)] }
    }

    fn shared() -> Vec<(Say, Link<Say>)> {
        let dropped = [Say::Written, Say::Due, Say::Unsure]
            .map(|from| (from, link(SayEvent::Drop, Say::Dropped, ANY_POSTER)));
        let ended = Say::ALL
            .iter()
            .filter(|state| state.is_open())
            .map(|&from| (from, link(SayEvent::PrEnded, Say::Dropped, APP)));
        dropped.into_iter().chain(ended).collect()
    }
}

pub fn table() -> TableDef {
    table_of::<Say>()
}

pub struct SayMove<'a> {
    pub event: SayEvent,
    pub who: Who<'a>,
    pub why: &'a str,
}

impl SayMove<'_> {
    pub fn send(&self, conn: &Db, reg: &Registry, key: &str, now: i64) -> Result<bool, Failure> {
        let sent = conn.write(|tx| self.apply(tx, reg, key, now))?;
        sent.map_or(Ok(false), |sent| sent.told().map(|_| true))
    }

    pub(crate) fn apply(
        &self,
        tx: &Tx<'_>,
        reg: &Registry,
        key: &str,
        now: i64,
    ) -> Result<Option<Sent>, Failure> {
        let kept = Kept::read(tx, Say::TABLE, key)?;
        let from = kept.as_ref().map(|kept| kept.state.as_str());
        let has_no_row = reg
            .table(Say::TABLE)
            .is_some_and(|table| table.row(from, self.event.as_str(), self.who).is_none());
        if has_no_row {
            return Ok(None);
        }
        let call = Call {
            tbl: Say::TABLE,
            key,
            event: self.event.as_str(),
            by: &self.who.to_string(),
            version: None,
            why: Some(self.why),
            job_kind: None,
        };
        call.apply(tx, reg, now, None).map(Some)
    }
}

#[cfg(test)]
#[path = "tests/say.rs"]
mod tests;
