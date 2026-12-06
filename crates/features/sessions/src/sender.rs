use crate::record::Record;
use crate::story::StoryLine;
use crate::tell::{Tell, TOLD};
use crate::Error;
use prw_core::keep;
use prw_core::sessions::Sessions;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;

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

    pub fn send(&self, session: &Record, text: &str) -> Result<(), Error> {
        let body = StoryLine::of(self.state_dir).added(session, text);
        if !session
            .cli
            .provider()
            .deliver_message(session.conversation.as_ref(), &body)
        {
            let Some(ref host) = session.host else {
                return Err(Error::Stored(format!(
                    "{} has no running host",
                    session.id
                )));
            };
            self.sessions
                .send(host, &body)
                .map_err(|why| Error::Stored(why.to_string()))?;
        }
        Ok(())
    }

    pub fn once(
        &self,
        conn: &mut Connection,
        now: i64,
        session: &Record,
        key: &str,
        heard: &str,
        text: &str,
    ) -> Result<bool, Error> {
        let tell = Tell::of(session.id.as_str(), key);
        if tell.stopped(conn) {
            return Ok(false);
        }
        let note = tell.note();
        let Some(before) = keep::Keep::on(conn).note_claim(TOLD, &note, heard)? else {
            return Ok(false);
        };
        if let Err(why) = self.send(session, text) {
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

#[cfg(test)]
#[path = "tests/sender.rs"]
mod tests;
