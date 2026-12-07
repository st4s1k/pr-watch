use std::path::Path;

use crate::Error;
use serde_json::{json, Value};

use prw_core::cli::log::SessionLog;
use prw_core::jira::{Fail, WorklogEntry, Wrote};
use prw_core::log;
use prw_core::session::Kind;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_errors::Report;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::keep;
use prw_store::store::Connection;
use prw_types::statedir::StateDir;
use prw_types::ticketkey::TicketKey;

use crate::record::Record;
use crate::stretch::Stretch;

const LEAST: i64 = 60;
const NOTE: &str = "worklog";
const LOGS: [Kind; 6] = [
    Kind::Plan,
    Kind::Build,
    Kind::Local,
    Kind::Fix,
    Kind::Check,
    Kind::Conflict,
];

pub struct Worked<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Worked<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    fn times_of(session: &Record) -> Vec<i64> {
        let Some(conv) = session.conversation.as_ref() else {
            return Vec::new();
        };
        let Some(log) = SessionLog::of(session.cli, Path::new(&session.folder), conv) else {
            return Vec::new();
        };
        log.entries().into_iter().filter_map(|e| e.at).collect()
    }

    fn tickets_of(conn: &Connection, session: &Record) -> Vec<String> {
        if !LOGS.contains(&session.kind) {
            return Vec::new();
        }
        let mut keys: Vec<String> = Vec::new();
        if session.kind == Kind::Fix {
            for (pr, note) in keep::Keep::on(conn).notes("pushed").unwrap_or_default() {
                let own = serde_json::from_str::<Value>(&note)
                    .is_ok_and(|note| note["own"] == session.id.as_str());
                let ticket = keep::Keep::on(conn)
                    .picture(PR, &pr)
                    .ok()
                    .flatten()
                    .and_then(|facts| serde_json::from_str::<Picture>(&facts).ok())
                    .and_then(|picture| picture.ticket)
                    .map(|ticket| ticket.to_string())
                    .unwrap_or_default();
                if own && !ticket.is_empty() && !keys.contains(&ticket) {
                    keys.push(ticket);
                }
            }
        }
        if keys.is_empty() && !session.key.is_empty() {
            let ticket = session.key.ticket().map(ToString::to_string);
            keys.push(ticket.unwrap_or_else(|| session.key.to_string()));
        }
        keys
    }

    fn note_key(session: &Record, key: &str) -> String {
        format!("{}:{key}", session.id)
    }

    fn marks(conn: &Connection, session: &Record) -> Vec<(String, i64)> {
        let under = format!("{}:", session.id);
        keep::Keep::on(conn)
            .notes_under(NOTE, &under)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(name, note)| {
                let upto = serde_json::from_str::<Value>(&note).ok()?["upto"].as_i64()?;
                Some((name[under.len()..].to_string(), upto))
            })
            .collect()
    }

    fn begins(marks: &[(String, i64)], session: &Record, key: &str) -> i64 {
        let own = marks
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, upto)| *upto);
        own.or_else(|| marks.iter().map(|(_, upto)| *upto).max())
            .unwrap_or(session.since)
    }

    fn source(session: &Record, key: &str) -> String {
        format!("jira-worklog:{}", Self::note_key(session, key))
    }

    fn recovered(&self, session: &Record, key: &str) {
        prw_errors::Record::recovered(self.state_dir, &Self::source(session, key));
        if session.key.ticket().is_some_and(|own| own.as_str() == key) {
            let unit = Self::source(session, &session.key.to_string());
            prw_errors::Record::recovered(self.state_dir, &unit);
        }
    }

    fn post(
        board: &dyn TicketBoard,
        session: &Record,
        key: &str,
        share: i64,
        began: i64,
    ) -> Result<bool, Fail> {
        let ticket: TicketKey = key.parse().map_err(|_| Fail::Failed {
            status: None,
            line: format!("invalid ticket key: {key}"),
        })?;
        let read = board.read_ticket(&ticket, TicketScope::Parent)?;
        if read.parent.is_none() {
            log::action(&format!(
                "{}: no time logged on {key}: it is a story",
                session.id
            ));
            return Ok(false);
        }
        let comment = format!("Worked by {} ({})", session.id, session.kind);
        let work = WorklogEntry::with_text(share, began, &comment);
        if let Wrote::AlreadyThere(id) = board.log_work(&ticket, &work)? {
            log::action(&format!(
                "{}: the {share}s on {key} are in Jira already (worklog {id})",
                session.id
            ));
        }
        Ok(true)
    }

    fn keep_mark(
        conn: &mut Connection,
        session: &Record,
        key: &str,
        share: i64,
        last: i64,
    ) -> Result<(), Error> {
        let before = keep::Keep::on(conn)
            .note_get(NOTE, &Self::note_key(session, key))
            .ok()
            .flatten()
            .and_then(|note| serde_json::from_str::<Value>(&note).ok())
            .and_then(|note| note["seconds"].as_i64())
            .unwrap_or(0);
        let note = json!({"seconds": before + share, "upto": last}).to_string();
        keep::Keep::on(conn)
            .note_put(NOTE, &Self::note_key(session, key), &note)
            .map_err(Error::from)
    }

    pub fn log_with(
        &self,
        conn: &mut Connection,
        board: &dyn TicketBoard,
        session: &Record,
        only: Option<&str>,
    ) {
        let keys = Self::tickets_of(conn, session);
        let times = Self::times_of(session);
        let kept = Self::marks(conn, session);
        let count = i64::try_from(keys.len()).unwrap_or(1);
        for key in keys
            .iter()
            .filter(|key| only.is_none_or(|one| one == key.as_str()))
        {
            let Some(stretch) = Stretch::of(&times, Self::begins(&kept, session, key)) else {
                continue;
            };
            let share = stretch.seconds / count;
            if share < LEAST {
                continue;
            }
            let (name, what) = (
                Self::source(session, key),
                format!("{key}: its time in Jira failed"),
            );
            match Self::post(board, session, key, share, stretch.first) {
                Ok(logged) => {
                    if logged {
                        log::action(&format!("{}: {share}s logged on {key}", session.id));
                        if let Err(why) = Self::keep_mark(conn, session, key, share, stretch.last) {
                            log::action(&format!(
                                "{}: the mark of {key} was not kept ({why}); the next try reads Jira first",
                                session.id
                            ));
                        }
                    }
                    self.recovered(session, key);
                }
                Err(fail) => {
                    let mut error = Report::new(&name, "error", &what);
                    error.detail = Some(fail.to_string());
                    error.fix_hint =
                        Some("It is tried again when the session ends or the ticket moves.".into());
                    error.send(self.state_dir);
                }
            }
        }
    }

    pub fn log(
        &self,
        conn: &mut Connection,
        board: Option<&dyn TicketBoard>,
        session: &Record,
        only: Option<&str>,
    ) {
        if Self::tickets_of(conn, session).is_empty() {
            return;
        }
        if let Some(board) = board {
            self.log_with(conn, board, session, only);
        }
    }

    pub fn log_live(&self, conn: &mut Connection, board: &dyn TicketBoard, key: &str) {
        for session in Record::live(conn).unwrap_or_default() {
            if Self::tickets_of(conn, &session)
                .iter()
                .any(|one| one == key)
            {
                self.log_with(conn, board, &session, Some(key));
            }
        }
    }
}
