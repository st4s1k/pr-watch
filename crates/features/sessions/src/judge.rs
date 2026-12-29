use std::path::Path;

use crate::Error;
use prw_core::cli::log::SessionLog;
use prw_core::cli::provider::Provider;
use prw_core::log::{self, OrLog};
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_pr::engine::PR;
use prw_pr::reread::Reread;
use prw_store::store::Db;
use prw_store::{door, keep};
use prw_types::statedir::StateDir;
use prw_types::{clock, SessionId};

use crate::end::End;
use crate::lane::Lane;
use crate::launch::Launcher;
use crate::pulse::Reach;
use crate::record::{Change, Record};
use crate::sender::{Sender, Sent};
use crate::signs::Sign;
use crate::tail::Call;
use crate::watchlog::{Entry, WatchLog};

const LOOKS: &str = "watchlooks";
const LIMIT: usize = 3;
const WINDOW: i64 = 12 * 3600;
const CALLS: usize = 20;
const MOVES: usize = 5;
const STEP: &str = "step";

pub const PR_MOVES: &[(&str, &str)] = &[
    (
        "note",
        "`ticket-workflow watch note <key> \"<why>\"`: leave it, it ends by itself",
    ),
    (
        "unblock",
        "`ticket-workflow watch unblock <key>`: close the PR Watch session that holds its folder",
    ),
    (
        "give-up-rebase",
        "`ticket-workflow watch give-up-rebase <key>`: give up a rebase left stopped in its folder",
    ),
    (
        "review",
        "`ticket-workflow watch review <key>`: one more review pass, for a finding nobody can close",
    ),
    (
        "your-call",
        "`ticket-workflow watch your-call <key> \"<why>\"`: send it to Your call, when none fits",
    ),
];
pub const STEP_MOVES: &[(&str, &str)] = &[
    (
        "note",
        "`ticket-workflow watch note <key> \"<why>\"`: leave it, it ends by itself",
    ),
    (
        "your-call",
        "`ticket-workflow watch your-call <key> \"<why>\"`: send it to Your call, when none fits",
    ),
];

pub struct KeyLook<'a> {
    pub tbl: &'a str,
    pub key: &'a str,
    pub state: &'a str,
    pub found: &'a str,
}

impl KeyLook<'_> {
    fn moves(&self) -> Vec<String> {
        let table = if self.tbl == PR { PR_MOVES } else { STEP_MOVES };
        table
            .iter()
            .map(|(_, line)| line.replace("<key>", self.key))
            .collect()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Resumed {
    Again,
    YourCall,
}

pub struct Judge<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
    pub conn: &'a mut Db,
}

impl Judge<'_> {
    fn looks(&self, id: &str, now: i64) -> Result<Vec<i64>, Error> {
        Self::looks_of(self.conn, id, now)
    }

    fn looks_of(conn: &Db, id: &str, now: i64) -> Result<Vec<i64>, Error> {
        let kept: Vec<i64> = keep::Keep::on(conn)
            .note_get(LOOKS, id)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Ok(kept.into_iter().filter(|at| now - at < WINDOW).collect())
    }

    pub fn spent(conn: &Db, id: &str, now: i64) -> bool {
        Self::looks_of(conn, id, now).is_ok_and(|kept| kept.len() >= LIMIT)
    }

    pub fn limit_words() -> String {
        format!("{LIMIT} times in {} hours", WINDOW / 3600)
    }

    pub fn watching(conn: &Db, key: &str) -> bool {
        Record::live(conn).is_ok_and(|live| {
            live.iter()
                .any(|one| one.kind == Kind::Watch && one.key.to_string() == key)
        })
    }

    pub fn wake_key(&mut self, look: &KeyLook, now: i64) -> Result<bool, Error> {
        self.start(look.key, &Judge::prompt_key(look), look.found, now)
    }

    fn start(&mut self, id: &str, text: &str, why: &str, now: i64) -> Result<bool, Error> {
        let mut kept = self.looks(id, now)?;
        if kept.len() >= LIMIT {
            log::action(&format!(
                "{id}: no look at it: {} already",
                Self::limit_words()
            ));
            return Ok(false);
        }
        let reach = Reach {
            state_dir: self.state_dir,
            sessions: self.sessions,
            programs: self.programs,
            claude: self.claude,
            notifier: self.notifier,
        };
        if reach.launch_look(id, text, why)? {
            kept.push(now);
            Self::keep_looks(self.conn, id, &kept);
        }
        Ok(true)
    }

    fn keep_looks(conn: &Db, id: &str, kept: &[i64]) {
        keep::Keep::on(conn)
            .note_put(LOOKS, id, &serde_json::json!(kept).to_string())
            .or_log("judge looks note");
    }

    pub(crate) fn wake_through(
        reach: &Reach,
        lane: &impl Lane,
        session: &Record,
        sign: Sign,
        now: i64,
    ) -> Result<bool, Error> {
        let id = session.id.to_string();
        let mut kept = lane.read(|db| Self::looks_of(db, &id, now))??;
        if kept.len() >= LIMIT {
            log::action(&format!(
                "{id}: no look at it: {} already",
                Self::limit_words()
            ));
            return Ok(false);
        }
        if reach.launch_look(&id, &Judge::prompt(session, sign), sign.word())? {
            kept.push(now);
            lane.write(move |db| Self::keep_looks(db, &id, &kept))
                .or_log("judge looks note");
        }
        Ok(true)
    }

    fn moved(&mut self, session: &Record, note: &str, now: i64) {
        log::action(&format!("{}: {note}", session.id));
        let silent = (now - session.event_at.max(session.tool_at).max(session.began)).max(0);
        Entry::of_session(self.conn, session, silent, now, note)
            .keep(self.conn, session.id.as_str());
    }

    fn live(&self, id: &str) -> Result<Record, Error> {
        let session_id: SessionId = id.parse().map_err(|_| Error::NotLive(id.into()))?;
        Record::get(self.conn, &session_id)?
            .filter(|session| session.state != "ended")
            .ok_or_else(|| Error::NotLive(id.into()))
    }

    pub fn note(&mut self, id: &str, why: &str, now: i64) -> Result<(), Error> {
        let session = self.live(id)?;
        self.moved(&session, &format!("left alone: {why}"), now);
        Ok(())
    }

    pub fn tell(&mut self, id: &str, text: &str, now: i64) -> Result<(), Error> {
        let session = self.live(id)?;
        let sent = Sender::new(self.state_dir, self.sessions).send(&session, text)?;
        if let Sent::NotNow(wait) = sent {
            return Err(Error::NotNow(session.id.to_string(), wait));
        }
        self.moved(&session, &format!("told: {text}"), now);
        Ok(())
    }

    pub fn resume(&mut self, id: &str, now: i64) -> Result<Resumed, Error> {
        let session = self.live(id)?;
        if session.restarted {
            self.moved(&session, "stuck again after a restart: Your call", now);
            End::of(self.state_dir, self.sessions, self.programs).close(self.conn, &session)?;
            return Ok(Resumed::YourCall);
        }
        let again = Change {
            restarted: Some(true),
            event: "end",
            ..Change::default()
        };
        Record::change(self.conn, &session.id, &again, now)?;
        self.moved(&session, "closed and started again", now);
        End::of(self.state_dir, self.sessions, self.programs).close(self.conn, &session)?;
        Launcher::resume_only(
            self.state_dir,
            self.sessions,
            self.programs,
            &session.id,
            session.go_on_words(),
        )?;
        Ok(Resumed::Again)
    }

    pub fn close(&mut self, id: &str, why: &str, now: i64) -> Result<Record, Error> {
        let session = self.live(id)?;
        self.moved(&session, &format!("closed: {why}"), now);
        End::of(self.state_dir, self.sessions, self.programs).close(self.conn, &session)?;
        Ok(session)
    }

    pub fn log_text(&self, id: &str) -> Result<String, Error> {
        let Some(session) = id
            .parse()
            .ok()
            .and_then(|sid| Record::get(self.conn, &sid).ok().flatten())
        else {
            return self.key_log_text(id);
        };
        let mut text = format!(
            "{id} · {} · {} · since {}\n\nWatch log:\n",
            session.kind,
            session.state,
            clock::stamp(session.began)
        );
        for line in WatchLog::read(self.conn, id).lines(clock::now()) {
            text.push_str(&line);
            text.push('\n');
        }
        text.push_str("\nLast calls:\n");
        let calls = session
            .conversation
            .as_ref()
            .and_then(|id| SessionLog::of(session.cli, Path::new(&session.folder), id))
            .map(|log| Call::calls_for(session.cli, log.path(), CALLS, session.began))
            .unwrap_or_default();
        if calls.is_empty() {
            text.push_str("no call since its start at ");
            text.push_str(&clock::local_time(session.began));
            text.push('\n');
        }
        for call in &calls {
            text.push_str(&call.line());
            text.push('\n');
        }
        Ok(text)
    }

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
            text.push_str(&one.at);
            text.push_str(" · ");
            text.push_str(&one.from);
            text.push_str(" -> ");
            text.push_str(&one.to);
            text.push_str(" · ");
            text.push_str(&one.by);
            text.push_str(" · ");
            text.push_str(&one.why);
            text.push('\n');
        }
        let found = Reread::said(self.conn, tbl, key, kept.since)
            .unwrap_or_else(|| "not read in this stay".into());
        text.push_str("\nThe read found: ");
        text.push_str(&found);
        text.push_str("\n\nMoves:\n");
        let look = KeyLook {
            tbl,
            key,
            state: &kept.state,
            found: &found,
        };
        for line in look.moves() {
            text.push_str(&line);
            text.push('\n');
        }
        Ok(text)
    }

    fn prompt_key(look: &KeyLook) -> String {
        let moves = look.moves();
        format!(
            "The key {key} has sat in {state} past its limit, and the read of the world did not move it: {found}. Run `ticket-workflow watch log {key}`, then ask for exactly one move: {moves}.",
            key = look.key,
            state = look.state,
            found = look.found,
            moves = moves.join("; "),
        )
    }

    fn prompt(session: &Record, sign: Sign) -> String {
        format!(
            "The session {id} ({kind}) shows a sign: {says}. Run `ticket-workflow watch log {id}`, then ask for exactly one move: `ticket-workflow watch note {id} \"<why>\"` to leave it, `tell`, `resume` or `close`.",
            id = session.id,
            kind = session.kind,
            says = sign.says(),
        )
    }
}

#[cfg(test)]
#[path = "tests/judge.rs"]
mod tests;
