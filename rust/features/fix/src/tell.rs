//! Which session hears about a PR, and telling it. A session hears each piece of work once.
use std::path::Path;

use prw_core::keep;
use prw_core::session::client;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_sessions::record::{self, Record};

/// The live session that holds the PR: the fix session PR Watch started, or any other that took it. A review session
/// only reads: it never hears fix work and never holds the PR for it.
pub fn holder(conn: &Connection, key: &str) -> Option<Record> {
    record::worker_of_pr(conn, key).ok().flatten()
}

/// Your session: the one of the PR's ticket (its plan or build session), else the one that holds the PR.
pub fn yours(conn: &Connection, key: &str, ticket: &str) -> Option<Record> {
    let ticket_session = (!ticket.is_empty())
        .then(|| {
            record::live(conn).ok().and_then(|live| {
                live.into_iter().find(|session| {
                    ["plan", "build"].contains(&session.kind.as_str()) && session.key == ticket
                })
            })
        })
        .flatten();
    ticket_session.or_else(|| holder(conn, key))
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
pub fn send(state_dir: &Path, session: &Record, text: &str) -> Result<(), String> {
    client::send(state_dir, &session.host, text)
}

/// Tell the session `text` about `heard` (the ids of the work in it) unless it heard just that already. Ok(true): sent.
pub fn once(
    conn: &mut Connection,
    (state_dir, now): (&Path, i64),
    session: &Record,
    key: &str,
    heard: &str,
    text: &str,
) -> Result<bool, String> {
    if stopped(conn, key, &session.id) {
        return Ok(false);
    }
    let note = format!("{}/{key}", session.id);
    let known = keep::note_get(conn, TOLD, &note).map_err(|why| why.line)?;
    if known.as_deref() == Some(heard) {
        return Ok(false);
    }
    send(state_dir, session, text)?;
    self::heard(conn, (&session.id, key), heard, now).map_err(|why| why.line)?;
    Ok(true)
}
