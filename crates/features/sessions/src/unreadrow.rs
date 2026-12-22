use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Mutex, PoisonError};

use prw_core::log;
use prw_core::session::Kind;
use prw_store::store::{Db, Row, SqlError, SqlResult};
use prw_types::TicketKey;
use prw_usage::Pass;

use crate::record::Record;
use crate::sessionkey::SessionKey;
use crate::Error;

static LOGGED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

#[derive(Debug)]
pub struct UnreadRow {
    pub id: String,
    pub kind: Option<Kind>,
    pub key: Option<SessionKey>,
    pub pr: String,
    pub ended: bool,
    pub why: Error,
    pub pass: Option<Pass>,
}

impl UnreadRow {
    pub(crate) fn of(row: &Row, why: SqlError) -> Self {
        Self {
            id: row.get(0).unwrap_or_default(),
            kind: row.get(1).ok(),
            key: row.get(2).ok(),
            pr: row.get(3).unwrap_or_default(),
            ended: Self::ended(row).unwrap_or(false),
            why: Error::Db(why),
            pass: Self::pass(row).ok(),
        }
    }

    pub fn may_work_on(&self, key: &str) -> bool {
        self.kind.is_none_or(Kind::on_ticket)
            && self.key.as_ref().is_some_and(|own| own.to_string() == key)
    }

    pub fn may_be_of(&self, pr: &str, tickets: &[TicketKey]) -> bool {
        let of_ticket = |key: &SessionKey| key.ticket().is_some_and(|own| tickets.contains(own));
        let names_nothing =
            self.pr.is_empty() && self.key.as_ref().is_none_or(SessionKey::is_empty);
        self.pr == pr || self.key.as_ref().is_some_and(of_ticket) || names_nothing
    }

    pub fn end(&self, conn: &mut Db) -> Result<(), Error> {
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = 'ended' WHERE id = ?1",
                [&self.id],
            )?;
            Ok(())
        })
    }

    pub fn log_once(&self) {
        let line = self.to_string();
        let first = LOGGED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(line.clone());
        if first {
            log::action(&line);
        }
    }

    pub(crate) fn apart(rows: Vec<Result<Record, UnreadRow>>) -> (Vec<Record>, Vec<UnreadRow>) {
        let mut read = Vec::new();
        let mut unread = Vec::new();
        for row in rows {
            match row {
                Ok(session) => read.push(session),
                Err(row) => unread.push(row),
            }
        }
        (read, unread)
    }

    fn ended(row: &Row) -> SqlResult<bool> {
        Ok(row.get::<_, String>(8)? == "ended")
    }

    fn pass(row: &Row) -> SqlResult<Pass> {
        let live = !Self::ended(row)?;
        let event: String = row.get(11)?;
        let event_at = row.get(12)?;
        Ok(Pass {
            kind: row.get(1)?,
            claude: row.get(6)?,
            cli: row.get(23)?,
            folder: row.get(9)?,
            began: row.get(7)?,
            live,
            ended: (!live && event == "end").then_some(event_at),
        })
    }
}

impl fmt::Display for UnreadRow {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.pr.is_empty() {
            write!(out, "session {} could not be read: {}", self.id, self.why)
        } else {
            write!(
                out,
                "{}: its session {} could not be read: {}",
                self.pr, self.id, self.why
            )
        }
    }
}
