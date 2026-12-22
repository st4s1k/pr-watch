use prw_core::config::Settings;
use prw_core::log;
use prw_core::table::Who;
use prw_pr::reread::{Found, Reread as Said};
use prw_sessions::judge::{Judge, KeyLook};
use prw_sessions::record::Record;
use prw_store::door::{self, Moved};
use prw_store::registry::Registry;
use prw_store::store::Db;
use std::fmt::Write as _;

use crate::flow::TABLE;
use crate::prs::TicketPrs;
use crate::reopen::Reopen;
use crate::rules::reread::{NextStep, RereadPlan, WatchResult};
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;

pub(crate) struct Reread<'a> {
    pub run: &'a TicketRun<'a>,
    pub now: i64,
}

impl Reread<'_> {
    #[cfg(test)]
    pub(crate) fn run(&self, reg: &Registry, conn: &mut Db) -> Vec<String> {
        let live = Record::live(conn).unwrap_or_default();
        self.run_on(reg, conn, &prw_pr::pictureshelf::PictureShelf::new(), &live)
    }

    pub(crate) fn run_on(
        &self,
        reg: &Registry,
        conn: &mut Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        live: &[Record],
    ) -> Vec<String> {
        let Self { run, now } = *self;
        let state_dir = run.state_dir;
        let settings = Settings::of(state_dir);
        let prs = TicketPrs::read_on(conn, shelf);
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
                    words: RereadPlan::waiting_words().into(),
                    to: None,
                }
            } else {
                match ticket.reread_in(conn, live) {
                    Ok(found) => found,
                    Err(why) => {
                        let line = RereadPlan::line(&one.key, &why.to_string());
                        log::action(&line);
                        lines.push(line);
                        continue;
                    }
                }
            };
            let mut line = RereadPlan::line(&one.key, &found.words);
            let mut looking = false;
            match (
                RereadPlan::next_step(
                    waiting,
                    found.to.is_some(),
                    !Ticket::sessions_in(live, &one.key).is_empty(),
                ),
                found.to,
            ) {
                (NextStep::Move, Some(event)) => {
                    let why = RereadPlan::move_why(&found.words);
                    match ticket.advance(conn, reg, event, &why, Who::Check, now) {
                        Ok(Moved::Moved { to, .. }) => {
                            let _ = write!(line, ", moved to {to}");
                        }
                        Ok(Moved::Same { .. }) => {}
                        Err(why) => {
                            let _ = write!(line, ", not moved: {why}");
                        }
                    }
                }
                (NextStep::WakeWatch, _) => {
                    let look = KeyLook {
                        tbl: TABLE,
                        key: &one.key,
                        state: def.word,
                        found: &found.words,
                    };
                    let outcome = self.look(conn, &look);
                    line.push_str(&outcome.suffix);
                    looking = outcome.looking;
                }
                (NextStep::Move, None) | (NextStep::KeepOnly, _) => {}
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
    fn look(&self, conn: &mut Db, look: &KeyLook) -> WatchResult {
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
            Ok(true) => RereadPlan::watch_started(),
            Ok(false) => {
                let why = RereadPlan::watch_park_why(&Judge::limit_words());
                let park_err = (door::ParkedLine {
                    tbl: look.tbl,
                    key: look.key,
                    line: &why,
                }
                .park(conn))
                .err()
                .map(|err| err.line);
                RereadPlan::watch_parked(&why, park_err.as_deref())
            }
            Err(why) => RereadPlan::watch_failed(&why.to_string()),
        }
    }
}

#[cfg(test)]
#[path = "tests/reread.rs"]
mod tests;
