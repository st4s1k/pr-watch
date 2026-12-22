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

impl<'a> Tell<'a> {
    pub fn of(session: &'a str, key: &'a str) -> Self {
        Self { session, key }
    }

    pub fn holder(conn: &Db, key: &str) -> Option<Record> {
        Self::holder_read(conn, key).ok().flatten()
    }

    pub fn holder_read(conn: &Db, key: &str) -> Result<Option<Record>, Error> {
        Ok(Record::worker_of_pr(conn, key)?.filter(Record::hears))
    }

    pub fn is_yours_to_change(&self, conn: &Db) -> bool {
        Self::holder(conn, self.key).is_some_and(|holder| holder.id.as_str() == self.session)
            || self.stopped(conn)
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

    pub fn heard(&self, conn: &mut Db, ids: &str, now: i64) -> Result<(), Failure> {
        let note = self.note();
        keep::Keep::on(conn).note_put(TOLD, &note, ids)?;
        keep::Keep::on(conn).note_put(TOLD_AT, &note, &now.to_string())
    }

    pub fn stopped(&self, conn: &Db) -> bool {
        keep::Keep::on(conn)
            .note_get(STOPPED, self.key)
            .is_ok_and(|kept| kept.as_deref() == Some(self.session))
    }

    pub(crate) fn note(&self) -> String {
        format!("{}/{}", self.session, self.key)
    }
}
