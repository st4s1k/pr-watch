//! One-shot requests to a host: what it is, its screen, a message for it, and the list of the live sessions. Blocking:
//! these words start no runtime.
use crate::statedir::StateDir;
use std::io;

use serde_json::Value;

use super::frame::{Frame, Kind};

impl StateDir {
    /// Asks the session `id` one thing and gives its JSON answer.
    fn ask_session(&self, id: &str, request: Frame) -> Result<Value, String> {
        let mut conn = self.connect_session(id).map_err(|why| match why.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => {
                format!("no session {id} is running")
            }
            _ => format!("session {id}: {why}"),
        })?;
        let broken = |why: io::Error| format!("session {id}: {why}");
        Frame::hello().write(&mut conn).map_err(broken)?;
        // The host's version is the lower of the two when it differs; the requests here exist in every version.
        match Frame::read(&mut conn).map_err(broken)? {
            Some(Frame {
                kind: Kind::Hello, ..
            }) => {}
            _ => return Err(format!("session {id} does not answer as a host")),
        }
        request.write(&mut conn).map_err(broken)?;
        let answer = Frame::read(&mut conn)
            .map_err(broken)?
            .ok_or_else(|| format!("session {id} closed without an answer"))?;
        serde_json::from_slice(&answer.body).map_err(|why| format!("session {id}: {why}"))
    }

    /// What the session is: id, job, ticket, PR, since, attached, pid.
    pub fn session_info(&self, id: &str) -> Result<Value, String> {
        self.ask_session(id, Frame::new(Kind::Info, Vec::new()))
    }

    /// The session's screen: `cols`, `rows` and its `lines`.
    pub fn live_screen(&self, id: &str) -> Result<Value, String> {
        self.ask_session(id, Frame::new(Kind::Screen, Vec::new()))
    }

    /// Types `text` into the session as a line.
    pub fn send_to_session(&self, id: &str, text: &str) -> Result<(), String> {
        self.ask_session(id, Frame::new(Kind::Send, text))
            .map(|_| ())
    }

    /// Types `keys` into the session as they are, with no Enter after them.
    pub fn press_in_session(&self, id: &str, keys: &[u8]) -> Result<(), String> {
        self.ask_session(id, Frame::new(Kind::Press, keys))
            .map(|_| ())
    }

    /// Closes the session: its program is killed and its host ends.
    pub fn end_session(&self, id: &str) -> Result<(), String> {
        self.ask_session(id, Frame::new(Kind::End, Vec::new()))
            .map(|_| ())
    }

    /// The live sessions; a socket whose host is gone is forgotten.
    pub fn list_sessions(&self) -> Vec<Value> {
        let mut live = Vec::new();
        for id in self.session_ids() {
            match self.session_info(&id) {
                Ok(session) => live.push(session),
                Err(_) => self.forget_session(&id),
            }
        }
        live
    }
}
