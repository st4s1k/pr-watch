use prw_core::config::Settings;
use prw_core::log;
use prw_core::table::Who;
use prw_pr::reread::{Found, Reread as Said};
use prw_sessions::judge::{Judge, KeyLook};
use prw_store::door::{self, Moved};
use prw_store::registry::Registry;
use prw_store::store::Db;
use std::fmt::Write as _;

use crate::flow::TABLE;
use crate::prs::TicketPrs;
use crate::reopen::Reopen;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

pub(crate) struct Reread<'a> {
    pub run: &'a TicketRun<'a>,
    pub now: i64,
}

impl Reread<'_> {
    pub(crate) fn run(&self, reg: &Registry, conn: &mut Db) -> Vec<String> {
        let Self { run, now } = *self;
        let state_dir = run.state_dir;
        let settings = Settings::of(state_dir);
        let prs = TicketPrs::read(conn);
        let mut lines = Vec::new();
        for one in door::KeyState::list(conn, reg, Some(TABLE)).unwrap_or_default() {
            if Judge::watching(conn, &one.key) {
                continue;
            }
            let due = Said::due(
                conn,
                reg,
                TABLE,
                &one.key,
                settings.auto_fix(),
                &settings,
                now,
            );
            let Ok(Some((kept, def))) = due else {
                continue;
            };
            let ticket = Ticket::of(conn, &one.key);
            let waiting = Reopen {
                state_dir,
                key: &one.key,
            }
            .waits(conn, &prs);
            let found = if waiting {
                Found {
                    words: "Jira reopened it: it waits for Start or its chat".into(),
                    to: None,
                }
            } else {
                ticket.reread(conn)
            };
            let mut line = format!("{}: read again at its limit: {}", one.key, found.words);
            let mut looking = false;
            if let Some(event) = found.to {
                let why = format!("read again at its limit: {}", found.words);
                match ticket.advance(conn, reg, event, &why, Who::Check, now) {
                    Ok(Moved::Moved { to, .. }) => {
                        let _ = write!(line, ", moved to {to}");
                    }
                    Ok(Moved::Same { .. }) => {}
                    Err(why) => {
                        let _ = write!(line, ", not moved: {why}");
                    }
                }
            } else if !waiting && ticket.sessions(conn).is_empty() {
                let look = KeyLook {
                    tbl: TABLE,
                    key: &one.key,
                    state: def.word,
                    found: &found.words,
                };
                let (said, again) = self.look(conn, &look);
                line.push_str(&said);
                looking = again;
            }
            let keep = if looking {
                Said::keep_looking
            } else {
                Said::keep
            };
            if let Err(why) = keep(conn, TABLE, &one.key, kept.since, &found.words) {
                let _ = write!(line, ", not kept: {}", why.line);
            }
            log::action(&line);
            lines.push(line);
        }
        lines
    }
}

impl Reread<'_> {
    fn look(&self, conn: &mut Db, look: &KeyLook) -> (String, bool) {
        let started = Judge {
            state_dir: self.run.state_dir,
            sessions: self.run.sessions,
            programs: self.run.programs,
            claude: self.run.claude,
            notifier: self.run.notifier,
            jira: self.run.jira,
            conn: &mut *conn,
        }
        .wake_key(look, self.now);
        match started {
            Ok(true) => (", the watch looks at it".into(), true),
            Ok(false) => {
                let why = format!("the watch looked at it {}", Judge::limit_words());
                let said = match (door::ParkedLine {
                    tbl: look.tbl,
                    key: look.key,
                    line: &why,
                }
                .park(conn))
                {
                    Ok(_) => format!(", Your call: {why}"),
                    Err(err) => format!(", not sent to Your call: {}", err.line),
                };
                (said, false)
            }
            Err(why) => (format!(", the watch did not start: {why}"), true),
        }
    }
}

#[cfg(test)]
#[path = "tests/reread.rs"]
mod tests;
