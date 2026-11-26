use crate::record::Record;
use crate::story::StoryLine;
use crate::Error;
use prw_core::keep;
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;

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

    pub fn holder(conn: &Connection, key: &str) -> Option<Record> {
        Record::worker_of_pr(conn, key)
            .ok()
            .flatten()
            .filter(Record::hears)
    }

    pub fn is_yours_to_change(&self, conn: &Connection) -> bool {
        Self::holder(conn, self.key).is_some_and(|holder| holder.id == self.session)
            || self.stopped(conn)
    }

    pub fn stop(&self, conn: &mut Connection) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(STOPPED, self.key, self.session)
    }

    pub fn again(&self, conn: &mut Connection) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(STOPPED, self.key)?;
        let note = self.note();
        keep::Keep::on(conn).note_del(TOLD, &note)?;
        keep::Keep::on(conn).note_del(TOLD_AT, &note)
    }

    pub fn heard(&self, conn: &mut Connection, ids: &str, now: i64) -> Result<(), Failure> {
        let note = self.note();
        keep::Keep::on(conn).note_put(TOLD, &note, ids)?;
        keep::Keep::on(conn).note_put(TOLD_AT, &note, &now.to_string())
    }

    pub fn stopped(&self, conn: &Connection) -> bool {
        keep::Keep::on(conn)
            .note_get(STOPPED, self.key)
            .is_ok_and(|kept| kept.as_deref() == Some(self.session))
    }

    fn note(&self) -> String {
        format!("{}/{}", self.session, self.key)
    }

    pub fn send(state_dir: &StateDir, session: &Record, text: &str) -> Result<(), Error> {
        Client::new(state_dir).send(
            &session.host,
            &StoryLine::of(state_dir).added(session, text),
        )?;
        Ok(())
    }

    pub fn once(
        conn: &mut Connection,
        state_dir: &StateDir,
        now: i64,
        session: &Record,
        key: &str,
        heard: &str,
        text: &str,
    ) -> Result<bool, Error> {
        let tell = Tell::of(&session.id, key);
        if tell.stopped(conn) {
            return Ok(false);
        }
        let note = tell.note();
        let Some(before) = keep::Keep::on(conn).note_claim(TOLD, &note, heard)? else {
            return Ok(false);
        };
        if let Err(why) = Self::send(state_dir, session, text) {
            let undone = match before {
                Some(ids) => keep::Keep::on(conn).note_put(TOLD, &note, &ids),
                None => keep::Keep::on(conn).note_del(TOLD, &note),
            };
            return Err(undone.map_or_else(Error::from, |()| why));
        }
        tell.heard(conn, heard, now)?;
        Ok(true)
    }
}
