//! One-shot requests to a host: what it is, its screen, a message for it, and the list of the live sessions. Blocking:
//! these words start no runtime.
use crate::statedir::StateDir;
use std::io;

use serde_json::Value;

use super::endpoint::{Connector, Endpoint};
use super::frame::{Frame, Kind};
use super::ClientError;

/// The requests to the hosts of one state folder.
pub struct Client<'a> {
    state: &'a StateDir,
}

impl<'a> Client<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    /// Asks the session `id` one thing and gives its JSON answer.
    fn ask(&self, id: &str, request: Frame) -> Result<Value, ClientError> {
        let mut conn = Connector::new(self.state)
            .connect(id)
            .map_err(|why| match why.kind() {
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => {
                    ClientError::NotRunning(id.to_string())
                }
                _ => ClientError::Session {
                    id: id.to_string(),
                    why,
                },
            })?;
        let broken = |why| ClientError::Session {
            id: id.to_string(),
            why,
        };
        Frame::hello().write(&mut conn).map_err(broken)?;
        // The host's version is the lower of the two when it differs; the requests here exist in every version.
        match Frame::read(&mut conn).map_err(broken)? {
            Some(Frame {
                kind: Kind::Hello, ..
            }) => {}
            _ => return Err(ClientError::NotAHost(id.to_string())),
        }
        request.write(&mut conn).map_err(broken)?;
        let answer = Frame::read(&mut conn)
            .map_err(broken)?
            .ok_or_else(|| ClientError::NoAnswer(id.to_string()))?;
        serde_json::from_slice(&answer.body).map_err(|why| ClientError::BadAnswer {
            id: id.to_string(),
            why,
        })
    }

    /// What the session is: id, job, ticket, PR, since, attached, pid.
    pub fn info(&self, id: &str) -> Result<Value, ClientError> {
        self.ask(id, Frame::new(Kind::Info, Vec::new()))
    }

    /// The session's screen: `cols`, `rows` and its `lines`.
    pub fn screen(&self, id: &str) -> Result<Value, ClientError> {
        self.ask(id, Frame::new(Kind::Screen, Vec::new()))
    }

    /// Sizes the session's terminal to `cols` x `rows` and gives the size it had.
    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<(u16, u16), ClientError> {
        let was = self.ask(id, Frame::size(Kind::Resize, cols, rows))?;
        let part = |name: &str| was[name].as_u64().and_then(|n| u16::try_from(n).ok());
        match (part("cols"), part("rows")) {
            (Some(cols), Some(rows)) => Ok((cols, rows)),
            _ => Err(ClientError::NoAnswer(id.to_string())),
        }
    }

    /// Types `text` into the session as a line.
    pub fn send(&self, id: &str, text: &str) -> Result<(), ClientError> {
        self.ask(id, Frame::new(Kind::Send, text)).map(|_| ())
    }

    /// Types `keys` into the session as they are, with no Enter after them.
    pub fn press(&self, id: &str, keys: &[u8]) -> Result<(), ClientError> {
        self.ask(id, Frame::new(Kind::Press, keys)).map(|_| ())
    }

    /// Closes the session: its program is killed and its host ends.
    pub fn end(&self, id: &str) -> Result<(), ClientError> {
        self.ask(id, Frame::new(Kind::End, Vec::new())).map(|_| ())
    }

    /// The live sessions; a socket whose host is gone is forgotten.
    pub fn list(&self) -> Vec<Value> {
        let mut live = Vec::new();
        for id in Endpoint::new(self.state).ids() {
            match self.info(&id) {
                Ok(session) => live.push(session),
                Err(_) => Endpoint::new(self.state).forget(&id),
            }
        }
        live
    }
}
