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
use prw_store::store::{AsRx, Db, Tx};
use prw_types::statedir::StateDir;
use prw_types::ticketkey::TicketKey;
use prw_types::{ConversationId, SessionId};

use crate::debt::{Debt, Owing};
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

struct LogWork<'a> {
    session: &'a Record,
    conversation: Option<&'a ConversationId>,
    keys: &'a [String],
    from: Option<i64>,
    only: Option<&'a str>,
}

pub struct Worked<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Worked<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    fn times_of(session: &Record, conversation: Option<&ConversationId>) -> Vec<i64> {
        let Some(conv) = conversation.or(session.conversation.as_ref()) else {
            return Vec::new();
        };
        let Some(log) = SessionLog::of(session.cli, Path::new(&session.folder), conv) else {
            return Vec::new();
        };
        log.entries().into_iter().filter_map(|e| e.at).collect()
    }

    pub(crate) fn tickets_of(conn: &impl AsRx, session: &Record) -> Vec<String> {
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

    fn mark_prefix(session: &Record, conversation: Option<&ConversationId>) -> String {
        match conversation.filter(|conv| session.conversation.as_ref() != Some(*conv)) {
            Some(conv) => format!("{}:{conv}:", session.id),
            None => format!("{}:", session.id),
        }
    }

    fn note_key(session: &Record, conversation: Option<&ConversationId>, key: &str) -> String {
        format!("{}{key}", Self::mark_prefix(session, conversation))
    }

    fn marks(
        conn: &impl AsRx,
        session: &Record,
        conversation: Option<&ConversationId>,
    ) -> Vec<(String, i64)> {
        let under = Self::mark_prefix(session, conversation);
        keep::Keep::on(conn)
            .notes_under(NOTE, &under)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(name, note)| {
                let tail = &name[under.len()..];
                if tail.contains(':') {
                    return None;
                }
                let upto = serde_json::from_str::<Value>(&note).ok()?["upto"].as_i64()?;
                Some((tail.to_string(), upto))
            })
            .collect()
    }

    pub(crate) fn fallback(conn: &impl AsRx, session: &Record) -> i64 {
        let under = format!("{}:", session.id);
        keep::Keep::on(conn)
            .notes_under(NOTE, &under)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(_, note)| serde_json::from_str::<Value>(&note).ok()?["upto"].as_i64())
            .max()
            .unwrap_or(session.since)
    }

    fn begins(marks: &[(String, i64)], key: &str, fallback: i64) -> i64 {
        marks
            .iter()
            .find(|(name, _)| name == key)
            .map_or(fallback, |(_, upto)| *upto)
    }

    fn source(id: &SessionId, key: &str) -> String {
        format!("jira-worklog:{id}:{key}")
    }

    fn recovered(&self, session: &Record, key: &str) {
        prw_errors::Record::recovered(self.state_dir, &Self::source(&session.id, key));
        if session.key.ticket().is_some_and(|own| own.as_str() == key) {
            let unit = Self::source(&session.id, &session.key.to_string());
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
        conn: &mut Db,
        session: &Record,
        conversation: Option<&ConversationId>,
        key: &str,
        share: i64,
        last: i64,
    ) -> Result<(), Error> {
        let name = Self::note_key(session, conversation, key);
        let before = keep::Keep::on(conn)
            .note_get(NOTE, &name)
            .ok()
            .flatten()
            .and_then(|note| serde_json::from_str::<Value>(&note).ok())
            .and_then(|note| note["seconds"].as_i64())
            .unwrap_or(0);
        let note = json!({"seconds": before + share, "upto": last}).to_string();
        keep::Keep::on(conn)
            .note_put(NOTE, &name, &note)
            .map_err(Error::from)
    }

    pub(crate) fn carry_marks(tx: &Tx<'_>, id: &SessionId, new: &SessionId) -> Result<(), Error> {
        Self::carry_under(tx, NOTE, id, new)
    }

    pub(crate) fn carry_under(
        tx: &Tx<'_>,
        kind: &str,
        id: &SessionId,
        new: &SessionId,
    ) -> Result<(), Error> {
        if id == new {
            return Ok(());
        }
        let under = format!("{id}:");
        for (name, note) in keep::Keep::on(tx).notes_under(kind, &under)? {
            let renamed = format!("{new}:{}", &name[under.len()..]);
            keep::put_note(tx, kind, &renamed, &note)?;
            keep::clear_note(tx, kind, &name)?;
        }
        Ok(())
    }

    fn stops(fail: &Fail) -> bool {
        !matches!(
            fail,
            Fail::Failed { status: Some(status), .. } if *status < 500 && *status != 429
        )
    }

    fn log_with(
        &self,
        conn: &mut Db,
        board: &dyn TicketBoard,
        work: &LogWork<'_>,
    ) -> Result<(), Fail> {
        let (session, keys) = (work.session, work.keys);
        let times = Self::times_of(session, work.conversation);
        let kept = Self::marks(conn, session, work.conversation);
        let from = work.from.unwrap_or_else(|| Self::fallback(conn, session));
        let count = i64::try_from(keys.len()).unwrap_or(1);
        let mut left = Ok(());
        for key in keys
            .iter()
            .filter(|key| work.only.is_none_or(|one| one == key.as_str()))
        {
            let Some(stretch) = Stretch::of(&times, Self::begins(&kept, key, from)) else {
                continue;
            };
            let share = stretch.seconds / count;
            if share < LEAST {
                continue;
            }
            let (name, what) = (
                Self::source(&session.id, key),
                format!("{key}: its time in Jira failed"),
            );
            match Self::post(board, session, key, share, stretch.first) {
                Ok(logged) => {
                    if logged {
                        log::action(&format!("{}: {share}s logged on {key}", session.id));
                        if let Err(why) = Self::keep_mark(
                            conn,
                            session,
                            work.conversation,
                            key,
                            share,
                            stretch.last,
                        ) {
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
                    error.fix_hint = Some("PR Watch tries it again at a later check.".into());
                    error.send(self.state_dir);
                    let stop = Self::stops(&fail);
                    left = Err(fail);
                    if stop {
                        break;
                    }
                }
            }
        }
        left
    }

    pub fn log_live(&self, conn: &mut Db, board: &dyn TicketBoard, key: &str) {
        for owing in Debt::of_key(conn, key) {
            if let Some(session) = Record::get(conn, &owing.id).ok().flatten() {
                let work = LogWork {
                    session: &session,
                    conversation: owing.debt.conversation.as_ref(),
                    keys: &owing.debt.keys,
                    from: Some(owing.debt.from),
                    only: Some(key),
                };
                let _ = self.log_with(conn, board, &work);
            }
        }
        for session in Record::live(conn).unwrap_or_default() {
            let keys = Self::tickets_of(conn, &session);
            if keys.iter().any(|one| one == key) {
                let work = LogWork {
                    session: &session,
                    conversation: None,
                    keys: &keys,
                    from: None,
                    only: Some(key),
                };
                let _ = self.log_with(conn, board, &work);
            }
        }
    }

    pub fn pay(&self, conn: &mut Db, board: &dyn TicketBoard) {
        for owing in Debt::all(conn) {
            let session = match Record::get(conn, &owing.id) {
                Ok(Some(session)) => session,
                Ok(None) => {
                    Debt::settle(conn, &owing);
                    continue;
                }
                Err(why) => {
                    log::action(&format!(
                        "{}: its record could not be read, its time stays owed: {why}",
                        owing.id
                    ));
                    continue;
                }
            };
            if Self::times_of(&session, owing.debt.conversation.as_ref()).is_empty() {
                self.give_up(conn, &owing, "no conversation is left to count");
                Debt::settle(conn, &owing);
                continue;
            }
            let work = LogWork {
                session: &session,
                conversation: owing.debt.conversation.as_ref(),
                keys: &owing.debt.keys,
                from: Some(owing.debt.from),
                only: None,
            };
            match self.log_with(conn, board, &work) {
                Ok(()) => Debt::settle(conn, &owing),
                Err(fail) if Self::stops(&fail) => return,
                Err(_) => {}
            }
        }
    }

    pub fn drop_lapsed(&self, conn: &mut Db, now: i64) {
        for owing in Debt::all(conn).iter().filter(|owing| owing.lapsed(now)) {
            self.give_up(conn, owing, "30 days passed");
            Debt::settle(conn, owing);
        }
    }

    fn give_up(&self, conn: &Db, owing: &Owing, why: &str) {
        log::action(&format!(
            "{}: its time on {} is dropped: {why}",
            owing.id,
            owing.debt.keys.join(", ")
        ));
        let open = prw_errors::Record::list(conn, true).unwrap_or_default();
        for key in &owing.debt.keys {
            let source = Self::source(&owing.id, key);
            for row in open
                .iter()
                .filter(|row| row.source == source && row.recovered_at.is_none())
            {
                let mut error = Report::new(&source, &row.severity, &row.message);
                error.detail.clone_from(&row.detail);
                error.fix_hint = Some(format!(
                    "Log it by hand: ticket-workflow jira worklog {key} <time>"
                ));
                error.send(self.state_dir);
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/worked.rs"]
mod tests;
