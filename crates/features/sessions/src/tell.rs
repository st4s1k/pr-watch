//! Which session hears about a PR, and telling it. A session hears each piece of work once.

use crate::record::Record;
use crate::story::StoryLine;
use crate::Error;
use prw_core::keep;
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;

/// The notes of what a session heard of a PR (key: `<session>/<pr>`): the ids of the work, and when.
pub const TOLD: &str = "told";
pub const TOLD_AT: &str = "toldat";
/// The note of the session you stopped telling a PR's work (key: the PR).
const STOPPED: &str = "tellstopped";

/// What one session is told of one PR.
pub struct Tell<'a> {
    pub session: &'a str,
    pub key: &'a str,
}

impl<'a> Tell<'a> {
    pub fn of(session: &'a str, key: &'a str) -> Self {
        Self { session, key }
    }

    /// The live session that holds the PR: the fix session PR Watch started, or any other that took it. It is the only one
    /// that hears the PR's findings, comments and failing checks. A review session only reads: it never hears fix work
    /// and never holds the PR for it; a ticket's plan or build session has no PR of its own and hears none of it (its
    /// guard refuses every fix). A conflict session and a failing-check session have one job each and hear none of it
    /// either (`Record::hears`): they still work on the PR (`Record::worker_of_pr`), so the fix session waits for their end.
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

    /// Stop telling: nothing more about this PR goes to the session by itself, and Send is refused.
    pub fn stop(&self, conn: &mut Connection) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(STOPPED, self.key, self.session)
    }

    /// Tell again: the open work goes to the session at the next check, as if it had heard none of it.
    pub fn again(&self, conn: &mut Connection) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(STOPPED, self.key)?;
        let note = self.note();
        keep::Keep::on(conn).note_del(TOLD, &note)?;
        keep::Keep::on(conn).note_del(TOLD_AT, &note)
    }

    /// The session heard the work `ids` of the PR just now.
    pub fn heard(&self, conn: &mut Connection, ids: &str, now: i64) -> Result<(), Failure> {
        let note = self.note();
        keep::Keep::on(conn).note_put(TOLD, &note, ids)?;
        keep::Keep::on(conn).note_put(TOLD_AT, &note, &now.to_string())
    }

    /// Whether you stopped telling this session the PR's work.
    pub fn stopped(&self, conn: &Connection) -> bool {
        keep::Keep::on(conn)
            .note_get(STOPPED, self.key)
            .is_ok_and(|kept| kept.as_deref() == Some(self.session))
    }

    /// The key of what this session heard of this PR.
    fn note(&self) -> String {
        format!("{}/{}", self.session, self.key)
    }

    /// Send `text` to the session.
    pub fn send(state_dir: &StateDir, session: &Record, text: &str) -> Result<(), Error> {
        Client::new(state_dir).send(
            &session.host,
            &StoryLine::of(state_dir).added(session, text),
        )?;
        Ok(())
    }

    /// Tell the session `text` about `heard` (the ids of the work in it) unless it heard just that already. Ok(true): sent.
    /// The telling is taken first, in one write, so two checks at the same moment tell once; a send that fails gives it back.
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
