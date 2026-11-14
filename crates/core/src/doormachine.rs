//! One key of a machine as the door keeps it, and `advance(event, who)`, the one way to send it a move. The door
//! decides and writes; this only says the move in the machine's own types.
use crate::door::{self, Call, Kept, Moved};
use crate::state::{Event, State};
use crate::store::Connection;
use crate::table::{Registry, Who};
use crate::wire::Failure;

/// A key of a machine as the door keeps it: its row (none before its first move) and the state the row names (none
/// with no row, or a word that is no state of the machine).
pub struct Machine<S: State> {
    key: String,
    kept: Option<Kept>,
    state: Option<S>,
}

impl<S: State> Machine<S> {
    /// The key with the row read for it: the row's word is parsed here, once.
    pub fn of(key: &str, kept: Option<Kept>) -> Machine<S> {
        let state = kept.as_ref().and_then(|kept| S::parse(&kept.state));
        Machine {
            key: key.into(),
            kept,
            state,
        }
    }

    /// The key with its row read from the machine's table.
    pub fn read(conn: &Connection, key: &str) -> Result<Machine<S>, Failure> {
        Ok(Machine::of(key, door::read(conn, S::TABLE, key)?))
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn row(&self) -> Option<&Kept> {
        self.kept.as_ref()
    }

    pub fn into_row(self) -> Option<Kept> {
        self.kept
    }

    pub fn state(&self) -> Option<S> {
        self.state
    }

    /// The row's version; 0 with none.
    pub fn version(&self) -> i64 {
        self.kept.as_ref().map_or(0, |kept| kept.version)
    }

    /// The one way to send a move: `event` by `who`, with the optional parts left out until `send`.
    pub fn advance<'a>(&'a self, event: S::Event, who: Who<'a>) -> Advance<'a, S> {
        Advance {
            key: &self.key,
            event,
            who,
            version: None,
            why: None,
            job_kind: None,
        }
    }
}

/// A move about to be sent: `Machine::advance` starts it and `send` takes it through the door.
#[must_use = "a move does nothing until it is sent"]
pub struct Advance<'a, S: State> {
    key: &'a str,
    event: S::Event,
    who: Who<'a>,
    version: Option<i64>,
    why: Option<&'a str>,
    job_kind: Option<&'a str>,
}

impl<'a, S: State> Advance<'a, S> {
    pub fn event(&self) -> S::Event {
        self.event
    }

    pub fn who(&self) -> Who<'a> {
        self.who
    }

    /// Only while the key is at `version`, the one the sender read; none: whatever is kept.
    pub fn pinned(mut self, version: Option<i64>) -> Self {
        self.version = version;
        self
    }

    pub fn why(mut self, why: &'a str) -> Self {
        self.why = Some(why);
        self
    }

    /// The kind of job the state it leads to runs: the row keeps its id. None: it runs none.
    pub fn job(mut self, kind: Option<&'a str>) -> Self {
        self.job_kind = kind;
        self
    }

    /// Through the door, which writes it: the state it led to, or the door's refusal.
    pub fn send(self, conn: &mut Connection, reg: &Registry, now: i64) -> Result<Moved, Failure> {
        let call = Call {
            tbl: S::TABLE,
            key: self.key,
            event: self.event.word(),
            by: &self.who.to_string(),
            version: self.version,
            why: self.why,
            job_kind: self.job_kind,
        };
        call.send(conn, reg, now)
    }
}
