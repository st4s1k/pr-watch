//! The judge of a stuck session: a fresh Sonnet session (kind `watch`) that reads the session's watch log and asks for
//! one move; the app makes it. A session gets 3 looks in 12 hours. The moves, each one line in the watch log and one in
//! actions.log: `note` (leave it), `tell` (a message), `resume` (close and start it again, once), `close` (end it; the
//! caller then sends its PR or ticket to Your call). "No session starts another or hands it work"
//! (dev/specs/state-machine.md): the judge asks, the app moves.

use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, keep, log};

use crate::launch::{self, Started};
use crate::options::Job;
use crate::record::{self, Change, Record};
use crate::signs::Sign;
use crate::watchlog::{Entry, WatchLog};
use crate::{end, tail, tell};

/// The note of the looks a session had (key: its id): the times, as JSON.
const LOOKS: &str = "watchlooks";
/// Looks a session gets in `WINDOW`.
const LIMIT: usize = 3;
const WINDOW: i64 = 12 * 3600;
/// What a session started again hears: its conversation has its first prompt already.
const GO_ON: &str = "Go on where you stopped.";
/// The calls `prw watch log` shows.
const CALLS: usize = 20;

/// What the judge is told first: the session and its sign.
fn prompt(session: &Record, sign: Sign) -> String {
    format!(
        "The session {id} ({kind}) shows a sign: {says}. Run `prw watch log {id}`, then ask for exactly one move: `prw watch note {id} \"<why>\"` to leave it, `tell`, `resume` or `close`.",
        id = session.id,
        kind = session.kind,
        says = sign.says(),
    )
}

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
    pub fn wake(&mut self, session: &Record, sign: Sign, now: i64) -> Result<bool, String> {
        let mut kept = self.looks(&session.id, now);
        if kept.len() >= LIMIT {
            log::action(&format!(
                "{}: no look at it: {LIMIT} looks in 12 hours already",
                session.id
            ));
            return Ok(false);
        }
        let text = prompt(session, sign);
        let job = Job {
            kind: Kind::Watch,
            repo: "",
            pr: "",
            ticket: &session.id,
            folder: None,
            input: &text,
            short: false,
        };
        if let Started::Started(judge) = launch::start(self.state_dir, &job)? {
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

    fn live(&self, id: &str) -> Result<Record, String> {
        record::get(self.conn, id)?
            .filter(|session| session.state != "ended")
            .ok_or_else(|| format!("{id} is not a live session"))
    }

    /// `note`: leave the session as it is, and say why.
    pub fn note(&mut self, id: &str, why: &str, now: i64) -> Result<(), String> {
        let session = self.live(id)?;
        self.moved(&session, &format!("left alone: {why}"), now);
        Ok(())
    }

    /// `tell`: one message to the session.
    pub fn tell(&mut self, id: &str, text: &str, now: i64) -> Result<(), String> {
        let session = self.live(id)?;
        tell::send(self.state_dir, &session, text)?;
        self.moved(&session, &format!("told: {text}"), now);
        Ok(())
    }

    /// `resume`: close the session and start it again in its conversation, once (the restart rule of `event`: the
    /// second time is Your call).
    pub fn resume(&mut self, id: &str, now: i64) -> Result<Resumed, String> {
        let session = self.live(id)?;
        if session.restarted {
            self.moved(&session, "stuck again after a restart: Your call", now);
            end::close(self.conn, self.state_dir, &session)?;
            return Ok(Resumed::YourCall);
        }
        let again = Change {
            restarted: Some(true),
            event: "end",
            ..Change::default()
        };
        record::change(self.conn, id, &again, now)?;
        self.moved(&session, "closed and started again", now);
        end::close(self.conn, self.state_dir, &session)?;
        launch::resume_with(self.state_dir, id, GO_ON)?;
        Ok(Resumed::Again)
    }

    /// `close`: end the session. Its PR or ticket goes to Your call at the caller.
    pub fn close(&mut self, id: &str, why: &str, now: i64) -> Result<Record, String> {
        let session = self.live(id)?;
        self.moved(&session, &format!("closed: {why}"), now);
        end::close(self.conn, self.state_dir, &session)?;
        Ok(session)
    }

    /// What `prw watch log <session>` prints: the watch log, then the last calls.
    pub fn log_text(&self, id: &str) -> Result<String, String> {
        let session =
            record::get(self.conn, id)?.ok_or_else(|| format!("no session {id} is kept"))?;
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
            .map(|path| tail::calls(&path, CALLS))
            .unwrap_or_default();
        for call in &calls {
            text.push_str(&format!("{}\n", tail::line(call)));
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prw_core::store;

    const NOW: i64 = 2_000_000;

    fn world(name: &str, looks: &[i64]) -> (Connection, StateDir) {
        let dir = StateDir::new(
            std::env::temp_dir().join(format!("prw-judge-{}-{name}", std::process::id())),
        );
        let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
        keep::note_put(
            &mut conn,
            LOOKS,
            "fix-1",
            &serde_json::json!(looks).to_string(),
        )
        .unwrap();
        (conn, dir)
    }

    fn session() -> Record {
        Record {
            id: "fix-1".into(),
            kind: Kind::Fix,
            ..Record::default()
        }
    }

    #[test]
    fn a_fourth_look_in_12_hours_is_refused() {
        let hour = 3600;
        let (mut conn, dir) = world("four", &[NOW - 11 * hour, NOW - 5 * hour, NOW - hour]);
        let got = Judge {
            state_dir: &dir,
            conn: &mut conn,
        }
        .wake(&session(), Sign::Silent, NOW);
        assert_eq!(got, Ok(false));
        drop(std::fs::remove_dir_all(&*dir));
    }

    #[test]
    fn looks_older_than_12_hours_do_not_count() {
        let hour = 3600;
        let old = [NOW - 13 * hour, NOW - 12 * hour - 1, NOW - 20 * hour];
        let (mut conn, dir) = world("old", &old);
        let judge = Judge {
            state_dir: &dir,
            conn: &mut conn,
        };
        assert!(judge.looks("fix-1", NOW).is_empty());
        drop(std::fs::remove_dir_all(&*dir));
    }

    #[test]
    fn the_judge_is_told_the_sign_and_the_one_word_to_read() {
        let said = prompt(&session(), Sign::Looping);
        assert!(said.contains("prw watch log fix-1"), "{said}");
        assert!(said.contains(Sign::Looping.says()), "{said}");
    }
}
