//! The judge of a stuck session: a fresh Sonnet session (kind `watch`) that reads the session's watch log and asks for
//! one move; the app makes it. A session gets 3 looks in 12 hours. The moves, each one line in the watch log and one in
//! actions.log: `note` (leave it), `tell` (a message), `resume` (close and start it again, once), `close` (end it; the
//! caller then sends its PR or ticket to Your call). "No session starts another or hands it work"
//! (dev/specs/state-machine.md): the judge asks, the app moves.

use crate::Error;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, keep, log};

use crate::launch::{Launcher, Started};
use crate::options::Job;
use crate::record::{Change, Record};
use crate::signs::Sign;
use crate::tail::Call;
use crate::watchlog::{Entry, WatchLog};
use crate::{end::End, tell::Tell};

/// The note of the looks a session had (key: its id): the times, as JSON.
const LOOKS: &str = "watchlooks";
/// Looks a session gets in `WINDOW`.
const LIMIT: usize = 3;
const WINDOW: i64 = 12 * 3600;
/// What a session started again hears: its conversation has its first prompt already.
const GO_ON: &str = "Go on where you stopped.";
/// The calls `prw watch log` shows.
const CALLS: usize = 20;

/// What `resume` did.
#[derive(Debug, PartialEq, Eq)]
pub enum Resumed {
    /// It was closed and started again.
    Again,
    /// It was started again before: the caller sends it to Your call.
    YourCall,
}

/// The state folder and the connection the judge's moves go through.
pub struct Judge<'a> {
    pub state_dir: &'a StateDir,
    pub conn: &'a mut Connection,
}

impl Judge<'_> {
    /// The times of the looks the session had in the last 12 hours.
    fn looks(&self, id: &str, now: i64) -> Vec<i64> {
        let kept: Vec<i64> = keep::note_get(self.conn, LOOKS, id)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        kept.into_iter().filter(|at| now - at < WINDOW).collect()
    }

    /// Starts the judge for `session`, which shows `sign`. Ok(false): the session had its 3 looks in 12 hours, none
    /// starts (one line in actions.log).
    pub fn wake(&mut self, session: &Record, sign: Sign, now: i64) -> Result<bool, Error> {
        let mut kept = self.looks(&session.id, now);
        if kept.len() >= LIMIT {
            log::action(&format!(
                "{}: no look at it: {LIMIT} looks in 12 hours already",
                session.id
            ));
            return Ok(false);
        }
        let text = Judge::prompt(session, sign);
        let job = Job {
            kind: Kind::Watch,
            repo: "",
            pr: "",
            ticket: &session.id,
            folder: None,
            input: &text,
            short: false,
        };
        if let Started::Started(judge) = Launcher::of(self.state_dir).start(&job)? {
            log::action(&format!(
                "{}: a look at it started ({}): {}",
                session.id,
                judge,
                sign.word()
            ));
            kept.push(now);
            let _ = keep::note_put(
                self.conn,
                LOOKS,
                &session.id,
                &serde_json::json!(kept).to_string(),
            );
        }
        Ok(true)
    }

    /// A line of the session's watch log and one of actions.log for a move.
    fn moved(&mut self, session: &Record, note: &str, now: i64) {
        log::action(&format!("{}: {note}", session.id));
        let silent = (now - session.event_at.max(session.tool_at).max(session.began)).max(0);
        Entry::of_session(self.conn, session, silent, now, note).keep(self.conn, &session.id);
    }

    fn live(&self, id: &str) -> Result<Record, Error> {
        Record::get(self.conn, id)?
            .filter(|session| session.state != "ended")
            .ok_or_else(|| Error::NotLive(id.into()))
    }

    /// `note`: leave the session as it is, and say why.
    pub fn note(&mut self, id: &str, why: &str, now: i64) -> Result<(), Error> {
        let session = self.live(id)?;
        self.moved(&session, &format!("left alone: {why}"), now);
        Ok(())
    }

    /// `tell`: one message to the session.
    pub fn tell(&mut self, id: &str, text: &str, now: i64) -> Result<(), Error> {
        let session = self.live(id)?;
        Tell::send(self.state_dir, &session, text)?;
        self.moved(&session, &format!("told: {text}"), now);
        Ok(())
    }

    /// `resume`: close the session and start it again in its conversation, once (the restart rule of `event`: the
    /// second time is Your call).
    pub fn resume(&mut self, id: &str, now: i64) -> Result<Resumed, Error> {
        let session = self.live(id)?;
        if session.restarted {
            self.moved(&session, "stuck again after a restart: Your call", now);
            End::of(self.state_dir).close(self.conn, &session)?;
            return Ok(Resumed::YourCall);
        }
        let again = Change {
            restarted: Some(true),
            event: "end",
            ..Change::default()
        };
        Record::change(self.conn, id, &again, now)?;
        self.moved(&session, "closed and started again", now);
        End::of(self.state_dir).close(self.conn, &session)?;
        Launcher::of(self.state_dir).resume_with(id, GO_ON)?;
        Ok(Resumed::Again)
    }

    /// `close`: end the session. Its PR or ticket goes to Your call at the caller.
    pub fn close(&mut self, id: &str, why: &str, now: i64) -> Result<Record, Error> {
        let session = self.live(id)?;
        self.moved(&session, &format!("closed: {why}"), now);
        End::of(self.state_dir).close(self.conn, &session)?;
        Ok(session)
    }

    /// What `prw watch log <session>` prints: the watch log, then the last calls.
    pub fn log_text(&self, id: &str) -> Result<String, Error> {
        let session = Record::get(self.conn, id)?.ok_or_else(|| Error::NoSession(id.into()))?;
        let mut text = format!(
            "{id} · {} · {} · since {}\n\nWatch log:\n",
            session.kind,
            session.state,
            clock::stamp(session.began)
        );
        for line in WatchLog::read(self.conn, id).lines() {
            text.push_str(&format!("{line}\n"));
        }
        text.push_str("\nLast calls:\n");
        let calls = prw_usage::units::log_of(&session.claude)
            .map(|path| Call::calls(&path, CALLS))
            .unwrap_or_default();
        for call in &calls {
            text.push_str(&format!("{}\n", call.line()));
        }
        Ok(text)
    }

    /// What the judge is told first: the session and its sign.
    fn prompt(session: &Record, sign: Sign) -> String {
        format!(
            "The session {id} ({kind}) shows a sign: {says}. Run `prw watch log {id}`, then ask for exactly one move: `prw watch note {id} \"<why>\"` to leave it, `tell`, `resume` or `close`.",
            id = session.id,
            kind = session.kind,
            says = sign.says(),
        )
    }
}

#[cfg(test)]
#[path = "tests/judge.rs"]
mod tests;
