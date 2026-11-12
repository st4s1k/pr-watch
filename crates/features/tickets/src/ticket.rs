//! A ticket as prw holds it: its key and the row the door kept for its step. Its actions are methods: callers ask the
//! ticket to move, they do not build the door's call. A ticket with no step yet has no row; its first move makes one.
use std::collections::HashMap;

use prw_core::door::{self, Advance, Kept, Machine, Moved, Refused};
use prw_core::store::Connection;
use prw_core::table::{Owner, Registry, Who};
use prw_core::wire::Failure;
use prw_sessions::record::{self, Record};
use serde_json::Value;

use crate::event::StepEvent;
use crate::flow::TABLE;
use crate::prs;
use crate::step::Step;

pub const STALE: &str = "This ticket changed: reload";

/// The version a click carries: a number, or the text of one. Anything else read nothing the table has.
fn version_of(sent: &Value) -> Option<i64> {
    sent.as_i64().or_else(|| sent.as_str()?.trim().parse().ok())
}

/// Whether a live session works on a ticket: it plans or builds.
fn is_work(one: &Record) -> bool {
    one.kind.on_ticket()
}

pub struct Ticket {
    machine: Machine<Step>,
}

impl Ticket {
    /// The ticket `key` with the step row kept for it, if it has one.
    pub fn of(conn: &Connection, key: &str) -> Ticket {
        Ticket {
            machine: Machine::of(key, door::read(conn, TABLE, key).ok().flatten()),
        }
    }

    pub fn key(&self) -> &str {
        self.machine.key()
    }

    fn kept(&self) -> Option<&Kept> {
        self.machine.row()
    }

    /// The row's version; 0 with none.
    pub fn version(&self) -> i64 {
        self.machine.version()
    }

    /// The tickets of `rows` that have a step, by key.
    pub fn with_steps(conn: &Connection, rows: &[&Value]) -> HashMap<String, Ticket> {
        rows.iter()
            .filter_map(|row| row["key"].as_str())
            .map(|key| (key.to_string(), Ticket::of(conn, key)))
            .filter(|(_, ticket)| ticket.has_step())
            .collect()
    }

    /// The repair of every step a refused claim parked, from before a claim asked the step table first: no step
    /// after Done clears that park.
    pub fn unpark_claimed(conn: &mut Connection) -> Result<usize, Failure> {
        let claimed = Refused {
            tbl: TABLE,
            event: StepEvent::Claimed.as_str(),
        };
        claimed.unpark(conn)
    }

    /// The ticket keys (a subtask's too) a plan or build session is alive on.
    pub fn working_keys(conn: &Connection) -> Vec<String> {
        record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .filter(is_work)
            .map(|one| one.key)
            .collect()
    }

    pub fn has_step(&self) -> bool {
        self.kept().is_some_and(|kept| !kept.state.is_empty())
    }

    /// The step is parked: it waits for your call.
    pub fn is_parked(&self) -> bool {
        self.kept().is_some_and(|kept| kept.parked)
    }

    /// The word the db keeps for its step; empty with none.
    pub fn id(&self) -> &str {
        self.kept().map_or("", |kept| kept.state.as_str())
    }

    /// The word the row keeps, empty or not; none when the ticket has no row.
    pub fn kept_state(&self) -> Option<&str> {
        self.kept().map(|kept| kept.state.as_str())
    }

    /// The word the db keeps for its step, none before a start.
    pub fn step_word(&self) -> Option<String> {
        self.has_step().then(|| self.id().to_string())
    }

    /// The step the db word names, if it names one.
    pub fn step(&self) -> Option<Step> {
        self.machine.state()
    }

    /// When the step was entered, if it has one.
    pub fn since(&self) -> Option<i64> {
        self.kept()
            .filter(|kept| !kept.state.is_empty())
            .map(|kept| kept.since)
    }

    /// Takes the ticket out of the step table: it has no step and starts over.
    pub fn forget(&self, conn: &mut Connection) -> Result<bool, String> {
        door::forget(conn, TABLE, self.key()).map_err(|failure| failure.line)
    }

    /// The plan and build sessions of this ticket alive now.
    pub fn sessions(&self, conn: &Connection) -> Vec<Record> {
        record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|one| one.key == self.key() && is_work(one))
            .collect()
    }

    /// The version a click pinned: none when it sent none (a script or a test), the kept one when it matches. A click
    /// that read another version is refused as stale.
    pub fn pinned(&self, sent: &Value) -> Result<Option<i64>, String> {
        if sent.is_null() {
            return Ok(None);
        }
        let read = version_of(sent).ok_or(STALE)?;
        if read == self.version() {
            Ok(Some(read))
        } else {
            Err(STALE.into())
        }
    }

    /// Why Start is refused on a ticket with a PR of yours in any state: the line that names it ("API-1 already has a
    /// PR: orders #167").
    pub fn pr_hold(&self, conn: &Connection) -> Option<String> {
        let key = self.key();
        match prs::by_ticket(conn).get(key).and_then(|prs| prs.first()) {
            Some(pr) => Some(format!(
                "{key} already has a PR: {} #{}",
                pr.repo, pr.number
            )),
            None => prs::delivered(conn, key).then(|| format!("{key} already has a merged PR")),
        }
    }

    /// `advance` through the door; a Build it also shows in the mirror.
    fn send(
        &self,
        (conn, reg): (&mut Connection, &Registry),
        advance: Advance<Step>,
        now: i64,
    ) -> Result<Moved, String> {
        let (event, who) = (advance.event(), advance.who());
        let moved = advance
            .send(conn, reg, now)
            .map_err(|failure| failure.line)?;
        if event == StepEvent::BuildIt {
            crate::mirror::built(conn, self.key(), who, now);
        }
        Ok(moved)
    }

    /// True when the step table has a row for `event` by `who` from this ticket's step: the door would not refuse it
    /// as no next step.
    pub fn takes(&self, reg: &Registry, event: StepEvent, who: Who) -> bool {
        reg.table(TABLE)
            .is_some_and(|table| table.row(self.kept_state(), event.as_str(), who).is_some())
    }

    /// `event` on this ticket's step by `who`, the job of the state it leads to named for the door.
    pub fn advance(
        &self,
        (conn, reg): (&mut Connection, &Registry),
        (event, why): (StepEvent, &str),
        who: Who,
        now: i64,
    ) -> Result<Moved, String> {
        // the job of the state the event leads to: asked of the table before the move
        let job_kind = reg.table(TABLE).and_then(|table| {
            let to = table
                .next_from(self.kept()?.state.as_str())
                .find(|row| row.event == event.as_str())?
                .to;
            match table.state(to)?.owner {
                Owner::Session(kind) => Some(kind.word()),
                Owner::Itself | Owner::You | Owner::App | Owner::Github | Owner::Nobody => None,
            }
        });
        let advance = self.machine.advance(event, who).why(why).job(job_kind);
        self.send((conn, reg), advance, now)
    }

    /// A click of My tickets: `event` as you, pinned to the version the page showed. (ok, the line when not): a click
    /// with no version moves on whatever is kept, one with another version is refused as stale.
    pub fn press(
        &self,
        at: (&mut Connection, &Registry),
        event: StepEvent,
        version: &Value,
        now: i64,
    ) -> (bool, String) {
        match self
            .pinned(version)
            .and_then(|pinned| self.move_as(at, (event, Who::You), pinned, now))
        {
            Ok(()) => (true, String::new()),
            Err(line) => (false, line),
        }
    }

    /// `event` as `who`, pinned to `version` when given: you press, or the app's Plan by itself starts it.
    pub fn move_as(
        &self,
        at: (&mut Connection, &Registry),
        (event, who): (StepEvent, Who),
        version: Option<i64>,
        now: i64,
    ) -> Result<(), String> {
        let why = if who == Who::You {
            "pressed on My tickets"
        } else {
            "Plan by itself"
        };
        let advance = self.machine.advance(event, who).pinned(version).why(why);
        self.send(at, advance, now).map(|_| ())
    }

    /// A subtask whose sibling is not done waits for it: the check starts its plan when the sibling ends.
    pub fn wait(&self, at: (&mut Connection, &Registry), now: i64) -> Option<String> {
        let advance = self
            .machine
            .advance(StepEvent::Wait, Who::App)
            .why("its sibling is not done");
        self.send(at, advance, now)
            .ok()
            .map(|_| format!("{}: waits for its sibling", self.key()))
    }
}
