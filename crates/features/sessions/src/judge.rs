//! The judge of a stuck session or key: a fresh Sonnet session (kind `watch`) that reads the watch log and asks for one
//! move; the app makes it. A session or a key (a PR, a ticket's step) gets 3 looks in 12 hours. The moves of a session,
//! each one line in the watch log and one in actions.log: `note` (leave it), `tell` (a message), `resume` (close and
//! start it again, once), `close` (end it; the caller then sends its PR or ticket to Your call). The moves of a key
//! are in `PR_MOVES` and `STEP_MOVES`; the app sends Your call, never the judge. "No session starts another or hands
//! it work" (dev/specs/state-machine.md): the judge asks, the app moves.

use crate::Error;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, door, keep, log};
use prw_pr::engine::PR;
use prw_pr::reread::Reread;

use crate::launch::{Launcher, Started};
use crate::options::Job;
use crate::record::{Change, Record};
use crate::signs::Sign;
use crate::tail::Call;
use crate::watchlog::{Entry, WatchLog};
use crate::{end::End, tell::Tell};

/// The note of the looks a session had (key: its id): the times, as JSON.
const LOOKS: &str = "watchlooks";
/// Looks a session or key gets in `WINDOW`.
const LIMIT: usize = 3;
const WINDOW: i64 = 12 * 3600;
/// The calls `prw watch log` shows.
const CALLS: usize = 20;
/// The moves of a key `prw watch log` shows.
const MOVES: usize = 5;
/// The table of a ticket's step.
const STEP: &str = "step";

/// What the judge may ask for on a PR: each word and when to pick it.
pub const PR_MOVES: &[(&str, &str)] = &[
    (
        "note",
        "`prw watch note <key> \"<why>\"`: leave it, it ends by itself",
    ),
    (
        "unblock",
        "`prw watch unblock <key>`: close the PR Watch session that holds its folder",
    ),
    (
        "give-up-rebase",
        "`prw watch give-up-rebase <key>`: give up a rebase left stopped in its folder",
    ),
    (
        "review",
        "`prw watch review <key>`: one more review pass, for a finding nobody can close",
    ),
    (
        "your-call",
        "`prw watch your-call <key> \"<why>\"`: send it to Your call, when none fits",
    ),
];
/// What the judge may ask for on a ticket's step.
pub const STEP_MOVES: &[(&str, &str)] = &[
    (
        "note",
        "`prw watch note <key> \"<why>\"`: leave it, it ends by itself",
    ),
    (
        "your-call",
        "`prw watch your-call <key> \"<why>\"`: send it to Your call, when none fits",
    ),
];

/// A key past its limit that the read of the world did not move: what the judge is woken for.
pub struct KeyLook<'a> {
    pub tbl: &'a str,
    pub key: &'a str,
    /// The state's word.
    pub state: &'a str,
    /// What the read found, in words.
    pub found: &'a str,
}

impl KeyLook<'_> {
    /// The words the judge may ask for on this key, each written for it.
    fn moves(&self) -> Vec<String> {
        let table = if self.tbl == PR { PR_MOVES } else { STEP_MOVES };
        table
            .iter()
            .map(|(_, line)| line.replace("<key>", self.key))
            .collect()
    }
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
    /// The times of the looks the session or key had in the last 12 hours.
    fn looks(&self, id: &str, now: i64) -> Vec<i64> {
        Self::looks_of(self.conn, id, now)
    }

    fn looks_of(conn: &Connection, id: &str, now: i64) -> Vec<i64> {
        let kept: Vec<i64> = keep::Keep::on(conn)
            .note_get(LOOKS, id)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        kept.into_iter().filter(|at| now - at < WINDOW).collect()
    }

    /// Whether `id` (a session or a key) had all its looks in the last 12 hours.
    pub fn spent(conn: &Connection, id: &str, now: i64) -> bool {
        Self::looks_of(conn, id, now).len() >= LIMIT
    }

    /// The limit of the looks in words, for a reason or a line: "3 times in 12 hours".
    pub fn limit_words() -> String {
        format!("{LIMIT} times in {} hours", WINDOW / 3600)
    }

    /// Whether a watch session looks at the key now: its look is not over, so no second starts and the key is not
    /// read again meanwhile.
    pub fn watching(conn: &Connection, key: &str) -> bool {
        Record::live(conn).is_ok_and(|live| {
            live.iter()
                .any(|one| one.kind == Kind::Watch && one.key == key)
        })
    }

    /// Starts the judge for `session`, which shows `sign`. Ok(false): the session had its 3 looks in 12 hours, none
    /// starts (one line in actions.log).
    pub fn wake(&mut self, session: &Record, sign: Sign, now: i64) -> Result<bool, Error> {
        self.start(&session.id, &Judge::prompt(session, sign), sign.word(), now)
    }

    /// Starts the judge for the key `look` names. Ok(false): the key had its 3 looks in 12 hours, none starts (one
    /// line in actions.log). The judge's job is on no PR, so no session of the PR's is mistaken for it.
    pub fn wake_key(&mut self, look: &KeyLook, now: i64) -> Result<bool, Error> {
        self.start(look.key, &Judge::prompt_key(look), look.found, now)
    }

    /// The looks of `id` counted and kept; the judge starts when it has one left.
    fn start(&mut self, id: &str, text: &str, why: &str, now: i64) -> Result<bool, Error> {
        let mut kept = self.looks(id, now);
        if kept.len() >= LIMIT {
            log::action(&format!(
                "{id}: no look at it: {} already",
                Self::limit_words()
            ));
            return Ok(false);
        }
        let job = Job {
            kind: Kind::Watch,
            repo: "",
            pr: "",
            ticket: id,
            folder: None,
            input: text,
            short: false,
        };
        if let Started::Started(judge) = Launcher::of(self.state_dir).start(&job)? {
            log::action(&format!("{id}: a look at it started ({judge}): {why}"));
            kept.push(now);
            let _ =
                keep::Keep::on(self.conn).note_put(LOOKS, id, &serde_json::json!(kept).to_string());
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
        Launcher::of(self.state_dir).resume_with(id, session.go_on_words())?;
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
        let Some(session) = Record::get(self.conn, id)? else {
            return self.key_log_text(id);
        };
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
            .map(|path| Call::calls(&path, CALLS, session.began))
            .unwrap_or_default();
        if calls.is_empty() {
            text.push_str(&format!(
                "no call since its start at {}\n",
                clock::local_time(session.began)
            ));
        }
        for call in &calls {
            text.push_str(&format!("{}\n", call.line()));
        }
        Ok(text)
    }

    /// What `prw watch log <key>` prints: the key's state, its last moves, what the read of its stay found and the moves
    /// the judge may ask for.
    fn key_log_text(&self, key: &str) -> Result<String, Error> {
        let (tbl, kept) = [PR, STEP]
            .into_iter()
            .find_map(|tbl| {
                let kept = door::Kept::read(self.conn, tbl, key).ok().flatten()?;
                Some((tbl, kept))
            })
            .ok_or_else(|| Error::NoSession(key.into()))?;
        let mut text = format!(
            "{key} · {} · since {}\n\nLast moves:\n",
            kept.state,
            clock::stamp(kept.since)
        );
        for one in door::MoveRow::recent(self.conn, tbl, key, MOVES).unwrap_or_default() {
            text.push_str(&format!(
                "{} · {} -> {} · {} · {}\n",
                one.at, one.from, one.to, one.by, one.why
            ));
        }
        let found = Reread::said(self.conn, tbl, key, kept.since)
            .unwrap_or_else(|| "not read in this stay".into());
        text.push_str(&format!("\nThe read found: {found}\n\nMoves:\n"));
        let look = KeyLook {
            tbl,
            key,
            state: &kept.state,
            found: &found,
        };
        for line in look.moves() {
            text.push_str(&format!("{line}\n"));
        }
        Ok(text)
    }

    /// What the judge is told first about a key: its state, what the read found, and the moves it may ask for.
    fn prompt_key(look: &KeyLook) -> String {
        let moves = look.moves();
        format!(
            "The key {key} has sat in {state} past its limit, and the read of the world did not move it: {found}. Run `prw watch log {key}`, then ask for exactly one move: {moves}.",
            key = look.key,
            state = look.state,
            found = look.found,
            moves = moves.join("; "),
        )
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
