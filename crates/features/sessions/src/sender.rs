use crate::record::Record;
use crate::story::StoryLine;
use crate::tell::{Tell, TOLD};
use crate::Error;
use prw_core::session::ClientError;
use prw_core::sessions::Sessions;
use prw_store::keep;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use prw_types::SessionId;

#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    Typed,
    NotNow,
}

pub struct Sender<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
}

impl<'a> Sender<'a> {
    pub fn new(state_dir: &'a StateDir, sessions: &'a dyn Sessions) -> Self {
        Self {
            state_dir,
            sessions,
        }
    }

    pub fn send(&self, session: &Record, text: &str) -> Result<Sent, Error> {
        if self.at_a_prompt(session) {
            return Ok(Sent::NotNow);
        }
        self.type_in(session, &StoryLine::of(self.state_dir).added(session, text))
    }

    pub fn plain(&self, session: &Record, text: &str) -> Result<Sent, Error> {
        if self.at_a_prompt(session) {
            return Ok(Sent::NotNow);
        }
        self.type_in(session, text)
    }

    pub fn to_host(&self, host: &SessionId, text: &str) -> Result<Sent, ClientError> {
        if self.waits(host, None) {
            return Ok(Sent::NotNow);
        }
        self.sessions.send(host, text).map(|()| Sent::Typed)
    }

    fn at_a_prompt(&self, session: &Record) -> bool {
        self.waits(&session.id, Some(session))
    }

    fn waits(&self, id: &SessionId, given: Option<&Record>) -> bool {
        let fresh = store::open(&self.state_dir.db())
            .ok()
            .and_then(|conn| Record::get(&conn, id).ok().flatten());
        fresh
            .as_ref()
            .or(given)
            .is_some_and(Record::waits_for_approval)
    }

    fn type_in(&self, session: &Record, body: &str) -> Result<Sent, Error> {
        if !session
            .cli
            .provider()
            .deliver_message(session.conversation.clone(), body)
        {
            let Some(ref host) = session.host else {
                return Err(Error::Stored(format!("{} has no running host", session.id)));
            };
            self.sessions
                .send(host, body)
                .map_err(|why| Error::Stored(why.to_string()))?;
        }
        Ok(Sent::Typed)
    }

    pub fn once(
        &self,
        conn: &mut Db,
        now: i64,
        session: &Record,
        key: &str,
        heard: &str,
        text: &str,
    ) -> Result<bool, Error> {
        let tell = Tell::of(session.id.as_str(), key);
        if tell.stopped(conn) || session.line.for_a_person() {
            return Ok(false);
        }
        let note = tell.note();
        let Some(before) = keep::Keep::on(conn).note_claim(TOLD, &note, heard)? else {
            return Ok(false);
        };
        let sent = self.send(session, text);
        if !matches!(sent, Ok(Sent::Typed)) {
            let undone = match before {
                Some(ids) => keep::Keep::on(conn).note_put(TOLD, &note, &ids),
                None => keep::Keep::on(conn).note_del(TOLD, &note),
            };
            return match sent {
                Err(why) => Err(undone.map_or_else(Error::from, |()| why)),
                _ => undone.map(|()| false).map_err(Error::from),
            };
        }
        tell.heard(conn, heard, now)?;
        Ok(true)
    }
}

#[cfg(test)]
#[path = "tests/sender.rs"]
mod tests;
