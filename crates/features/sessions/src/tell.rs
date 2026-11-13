//! Which session hears about a PR, and telling it. A session hears each piece of work once.

use crate::record::{self, Record};
use crate::Error;
use prw_core::keep;
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;

/// The live session that holds the PR: the fix session PR Watch started, or any other that took it. It is the only one
/// that hears the PR's findings, comments and failing checks. A review session only reads: it never hears fix work
/// and never holds the PR for it; a ticket's plan or build session has no PR of its own and hears none of it (its
/// guard refuses every fix). A conflict session and a failing-check session have one job each and hear none of it
/// either (`Record::hears`): they still work on the PR (`record::worker_of_pr`), so the fix session waits for their end.
pub fn holder(conn: &Connection, key: &str) -> Option<Record> {
    record::worker_of_pr(conn, key)
        .ok()
        .flatten()
        .filter(Record::hears)
}

/// The note of the session you stopped telling a PR's work (key: the PR).
const STOPPED: &str = "tellstopped";

/// Stop telling: nothing more about this PR goes to the session by itself, and Send is refused.
pub fn stop(conn: &mut Connection, key: &str, session: &str) -> Result<(), Failure> {
    keep::note_put(conn, STOPPED, key, session)
}

/// Tell again: the open work goes to the session at the next check, as if it had heard none of it.
pub fn again(conn: &mut Connection, key: &str, session: &str) -> Result<(), Failure> {
    keep::note_del(conn, STOPPED, key)?;
    let note = format!("{session}/{key}");
    keep::note_del(conn, "told", &note)?;
    keep::note_del(conn, TOLD_AT, &note)
}

/// The notes of what a session heard of a PR (key: `<session>/<pr>`): the ids of the work, and when.
pub const TOLD: &str = "told";
pub const TOLD_AT: &str = "toldat";

/// The session heard the work `ids` of the PR just now.
pub fn heard(
    conn: &mut Connection,
    (session, key): (&str, &str),
    ids: &str,
    now: i64,
) -> Result<(), Failure> {
    let note = format!("{session}/{key}");
    keep::note_put(conn, TOLD, &note, ids)?;
    keep::note_put(conn, TOLD_AT, &note, &now.to_string())
}

/// Whether you stopped telling this session the PR's work.
pub fn stopped(conn: &Connection, key: &str, session: &str) -> bool {
    keep::note_get(conn, STOPPED, key).is_ok_and(|kept| kept.as_deref() == Some(session))
}

/// Send `text` to the session.
pub fn send(state_dir: &StateDir, session: &Record, text: &str) -> Result<(), Error> {
    Client::new(state_dir)
        .send(
            &session.host,
            &crate::story::added(state_dir, session, text),
        )
        .map_err(Error::Core)
}

/// Tell the session `text` about `heard` (the ids of the work in it) unless it heard just that already. Ok(true): sent.
/// The telling is taken first, in one write, so two checks at the same moment tell once; a send that fails gives it back.
pub fn once(
    conn: &mut Connection,
    (state_dir, now): (&StateDir, i64),
    session: &Record,
    key: &str,
    heard: &str,
    text: &str,
) -> Result<bool, Error> {
    if stopped(conn, key, &session.id) {
        return Ok(false);
    }
    let note = format!("{}/{key}", session.id);
    let Some(before) = keep::note_claim(conn, TOLD, &note, heard)? else {
        return Ok(false);
    };
    if let Err(why) = send(state_dir, session, text) {
        let undone = match before {
            Some(ids) => keep::note_put(conn, TOLD, &note, &ids),
            None => keep::note_del(conn, TOLD, &note),
        };
        return Err(undone.map_or_else(Error::from, |()| why));
    }
    self::heard(conn, (&session.id, key), heard, now)?;
    Ok(true)
}
