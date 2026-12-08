use prw_types::sessionid::SessionId;
use prw_types::statedir::StateDir;
use std::io;

use serde_json::Value;

use super::endpoint::{Connector, Endpoint};
use super::frame::{Frame, Kind};
use prw_core::session::ClientError;

pub struct Client<'a> {
    state: &'a StateDir,
}

impl<'a> Client<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    fn ask(&self, id: &SessionId, request: &Frame) -> Result<Value, ClientError> {
        let mut conn = Connector::new(self.state)
            .connect(id.as_str())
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
        match Frame::read(&mut conn).map_err(broken)? {
            Some(hello) if hello.kind == Kind::Hello => {
                if hello.protocol() < request.kind.asked_since() {
                    return Err(ClientError::Older(id.to_string()));
                }
            }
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

    pub fn info(&self, id: &SessionId) -> Result<Value, ClientError> {
        self.ask(id, &Frame::new(Kind::Info, Vec::new()))
    }

    pub fn screen(&self, id: &SessionId) -> Result<Value, ClientError> {
        self.ask(id, &Frame::new(Kind::Screen, Vec::new()))
    }

    pub fn screen_with_history(&self, id: &SessionId, since: &str) -> Result<Value, ClientError> {
        self.ask(id, &Frame::new(Kind::Screen, format!("since:{since}")))
    }

    pub fn resize(&self, id: &SessionId, cols: u16, rows: u16) -> Result<(u16, u16), ClientError> {
        let was = self.ask(id, &Frame::size(Kind::Resize, cols, rows))?;
        let part = |name: &str| was[name].as_u64().and_then(|n| u16::try_from(n).ok());
        match (part("cols"), part("rows")) {
            (Some(cols), Some(rows)) => Ok((cols, rows)),
            _ => Err(ClientError::NoAnswer(id.to_string())),
        }
    }

    pub fn send(&self, id: &SessionId, text: &str) -> Result<(), ClientError> {
        self.ask(id, &Frame::new(Kind::Send, text)).map(|_| ())
    }

    pub fn press(&self, id: &SessionId, keys: &[u8]) -> Result<(), ClientError> {
        self.ask(id, &Frame::new(Kind::Press, keys)).map(|_| ())
    }

    pub fn end(&self, id: &SessionId) -> Result<(), ClientError> {
        self.ask(id, &Frame::new(Kind::End, Vec::new())).map(|_| ())
    }

    pub fn list(&self) -> Vec<Value> {
        let mut live = Vec::new();
        for raw in Endpoint::new(self.state).ids() {
            let Ok(id) = raw.parse::<SessionId>() else {
                Endpoint::new(self.state).forget(&raw);
                continue;
            };
            match self.info(&id) {
                Ok(session) => live.push(session),
                Err(_) => Endpoint::new(self.state).forget(&raw),
            }
        }
        live
    }
}

#[cfg(all(test, unix))]
#[path = "tests/client.rs"]
mod tests;
