use crate::error::Error;
use crate::record::Record;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;

pub const TOLD: &str = "told";
pub const TOLD_AT: &str = "toldat";
const STOPPED: &str = "tellstopped";

pub struct Tell<'a> {
    pub session: &'a str,
    pub key: &'a str,
}

pub enum Listener {
    Nobody,
    Stopped(Record),
    Hears(Record),
}

impl<'a> Tell<'a> {
    pub fn of(session: &'a str, key: &'a str) -> Self {
        Self { session, key }
    }

    pub fn holder(conn: &Db, key: &str) -> Result<Option<Record>, Error> {
        Ok(Record::worker_of_pr(conn, key)?.filter(Record::hears))
    }

    pub fn listener(conn: &Db, key: &str) -> Result<Listener, Error> {
        let Some(holder) = Self::holder(conn, key)? else {
            return Ok(Listener::Nobody);
        };
        Ok(if Tell::of(holder.id.as_str(), key).stopped(conn)? {
            Listener::Stopped(holder)
        } else {
            Listener::Hears(holder)
        })
    }

    pub fn is_yours_to_change(&self, conn: &Db) -> Result<bool, Error> {
        let holds =
            Self::holder(conn, self.key)?.is_some_and(|holder| holder.id.as_str() == self.session);
        Ok(holds || self.stopped(conn)?)
    }

    pub fn stop(&self, conn: &mut Db) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(STOPPED, self.key, self.session)
    }

    pub fn again(&self, conn: &mut Db) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(STOPPED, self.key)?;
        self.forget_told(conn)
    }

    pub fn forget_told(&self, conn: &mut Db) -> Result<(), Failure> {
        let note = self.note();
        keep::Keep::on(conn).note_del(TOLD, &note)?;
        keep::Keep::on(conn).note_del(TOLD_AT, &note)
    }

    pub fn forget_all(conn: &mut Db, key: &str) -> Result<(), Failure> {
        let notes = keep::Keep::on(conn);
        for kind in [TOLD, TOLD_AT] {
            for (note, _) in notes.notes(kind)? {
                if note.split_once('/').is_some_and(|(_, pr)| pr == key) {
                    notes.note_del(kind, &note)?;
                }
            }
        }
        Ok(())
    }

    pub fn heard(&self, conn: &mut Db, ids: &str, now: i64) -> Result<(), Failure> {
        let note = self.note();
        keep::Keep::on(conn).note_put(TOLD, &note, ids)?;
        keep::Keep::on(conn).note_put(TOLD_AT, &note, &now.to_string())
    }

    pub fn stopped(&self, conn: &Db) -> Result<bool, Failure> {
        let kept = keep::Keep::on(conn).note_get(STOPPED, self.key)?;
        Ok(kept.as_deref() == Some(self.session))
    }

    pub(crate) fn note(&self) -> String {
        format!("{}/{}", self.session, self.key)
    }
}
