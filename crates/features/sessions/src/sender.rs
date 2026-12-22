use crate::record::Record;
use crate::story::StoryLine;
use crate::tell::{Tell, TOLD};
use crate::wait::Wait;
use crate::Error;
use prw_core::log::{self, OrLog};
use prw_core::session::ClientError;
use prw_core::sessions::Sessions;
use prw_store::keep;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use prw_types::{clock, SessionId};

pub(crate) const OPENED: &str = "opened";

#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    Typed,
    NotNow(Wait),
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
        self.plain(session, &StoryLine::of(self.state_dir).added(session, text))
    }

    pub fn plain(&self, session: &Record, text: &str) -> Result<Sent, Error> {
        if let Some(sent) = self.held(&session.id, Some(session), text)? {
            return Ok(sent);
        }
        self.type_in(session, text)
    }

    pub fn to_host(&self, host: &SessionId, text: &str) -> Result<Sent, ClientError> {
        if let Some(sent) = self.held(host, None, text)? {
            return Ok(sent);
        }
        self.sessions.send(host, text).map(|()| Sent::Typed)
    }

    fn held(
        &self,
        id: &SessionId,
        given: Option<&Record>,
        text: &str,
    ) -> Result<Option<Sent>, ClientError> {
        let unread = |why: Error| {
            log::action(&format!("{id}: nothing typed, its record failed: {why}"));
            Ok(Some(Sent::NotNow(Wait::Unread)))
        };
        let mut conn = match store::open(&self.state_dir.db()) {
            Ok(conn) => conn,
            Err(why) => return unread(why.into()),
        };
        let fresh = match Record::get(&conn, id) {
            Ok(fresh) => fresh,
            Err(why) => return unread(why),
        };
        if let (Some(kept), Some(given)) = (fresh.as_ref(), given) {
            if kept.state == "ended" && given.state != "ended" {
                return Ok(Some(Sent::NotNow(Wait::Ended)));
            }
            if kept.began != given.began {
                return Ok(Some(Self::not_now(kept, Wait::Start)));
            }
        }
        let Some(session) = fresh.as_ref().or(given) else {
            return Ok(None);
        };
        if let Some(wait) = session.waits() {
            return Ok(Some(Self::not_now(session, wait)));
        }
        if !session.unheard() {
            return Ok(None);
        }
        match Record::take_first(&mut conn, &session.id, text) {
            Ok(true) => {}
            Ok(false) => return Ok(Some(Sent::NotNow(Wait::Start))),
            Err(why) => return unread(why),
        }
        if let Err(why) = self.open(session) {
            Record::set_first(&mut conn, &session.id, "").or_log("untyped first message");
            return Err(why);
        }
        let now = clock::now().to_string();
        keep::Keep::on(&conn)
            .note_put(OPENED, session.id.as_str(), &now)
            .or_log("opening line note");
        Ok(Some(Sent::Typed))
    }

    fn not_now(session: &Record, wait: Wait) -> Sent {
        Sent::NotNow(if session.state == "ended" {
            Wait::Ended
        } else {
            wait
        })
    }

    pub(crate) fn open(&self, session: &Record) -> Result<(), ClientError> {
        let (Some(host), Some(opening)) = (&session.host, session.opening()) else {
            return Err(ClientError::NotRunning(session.id.to_string()));
        };
        self.sessions.send(host, opening)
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
        if tell.stopped(conn)? || session.line.for_a_person() {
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
