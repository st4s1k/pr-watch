//! One-shot requests to a host: what it is, its screen, a message for it, and the list of the live sessions. Blocking:
//! these words start no runtime.
use std::io;
use std::path::Path;

use serde_json::Value;

use super::endpoint::{self, connect};
use super::frame::{Frame, Kind};

/// Asks the session `id` one thing and gives its JSON answer.
fn ask(state_dir: &Path, id: &str, request: Frame) -> Result<Value, String> {
    let mut conn = connect(state_dir, id).map_err(|why| match why.kind() {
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
pub fn info(state_dir: &Path, id: &str) -> Result<Value, String> {
    ask(state_dir, id, Frame::new(Kind::Info, Vec::new()))
}

/// The session's screen: `cols`, `rows` and its `lines`.
pub fn screen(state_dir: &Path, id: &str) -> Result<Value, String> {
    ask(state_dir, id, Frame::new(Kind::Screen, Vec::new()))
}

/// Types `text` into the session as a line.
pub fn send(state_dir: &Path, id: &str, text: &str) -> Result<(), String> {
    ask(state_dir, id, Frame::new(Kind::Send, text)).map(|_| ())
}

/// Types `keys` into the session as they are, with no Enter after them.
pub fn press(state_dir: &Path, id: &str, keys: &[u8]) -> Result<(), String> {
    ask(state_dir, id, Frame::new(Kind::Press, keys)).map(|_| ())
}

/// Closes the session: its program is killed and its host ends.
pub fn end(state_dir: &Path, id: &str) -> Result<(), String> {
    ask(state_dir, id, Frame::new(Kind::End, Vec::new())).map(|_| ())
}

/// The live sessions; a socket whose host is gone is forgotten.
pub fn list(state_dir: &Path) -> Vec<Value> {
    let mut live = Vec::new();
    for id in endpoint::ids(state_dir) {
        match info(state_dir, &id) {
            Ok(session) => live.push(session),
            Err(_) => endpoint::forget(state_dir, &id),
        }
    }
    live
}
