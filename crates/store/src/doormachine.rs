use crate::door::{Call, Kept, Moved};
use crate::registry::Registry;
use crate::store::{AsRx, Db};
use prw_core::state::{Event, State};
use prw_core::table::Who;
use prw_types::failure::Failure;

pub struct Machine<S: State> {
    key: String,
    kept: Option<Kept>,
    state: Option<S>,
}

impl<S: State> Machine<S> {
    pub fn of(key: &str, kept: Option<Kept>) -> Machine<S> {
        let state = kept.as_ref().and_then(|kept| S::parse(&kept.state));
        Machine {
            key: key.into(),
            kept,
            state,
        }
    }

    pub fn read(conn: &impl AsRx, key: &str) -> Result<Machine<S>, Failure> {
        Ok(Machine::of(key, Kept::read(conn, S::TABLE, key)?))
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

    pub fn version(&self) -> i64 {
        self.kept.as_ref().map_or(0, |kept| kept.version)
    }

    pub fn advance<'a>(&'a self, event: S::Event, who: Who<'a>) -> Advance<'a, S> {
        Advance {
            key: &self.key,
            event,
            who,
            version: None,
            read: self.version(),
            why: None,
            job_kind: None,
        }
    }
}

#[must_use = "a move does nothing until it is sent"]
pub struct Advance<'a, S: State> {
    key: &'a str,
    event: S::Event,
    who: Who<'a>,
    version: Option<i64>,
    read: i64,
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

    pub fn pinned(mut self, version: Option<i64>) -> Self {
        self.version = version;
        self
    }

    pub fn why(mut self, why: &'a str) -> Self {
        self.why = Some(why);
        self
    }

    pub fn job(mut self, kind: Option<&'a str>) -> Self {
        self.job_kind = kind;
        self
    }

    pub fn send(self, conn: &mut Db, reg: &Registry, now: i64) -> Result<Moved, Failure> {
        let call = Call {
            tbl: S::TABLE,
            key: self.key,
            event: self.event.word(),
            by: &self.who.to_string(),
            version: self.version,
            why: self.why,
            job_kind: self.job_kind,
        };
        match self.version {
            Some(_) => call.send(conn, reg, now),
            None => call.send_at(conn, reg, now, self.read),
        }
    }
}

#[cfg(test)]
#[path = "tests/doormachine.rs"]
mod tests;
