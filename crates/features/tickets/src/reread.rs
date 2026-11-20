//! A ticket's step past its limit is read again from the world, once a stay: its plan and build sessions, and Jira
//! (`Flow::follow` read Jira's moves earlier in the same check, so a step still here is yours and not done;
//! `Ticket::reread` decides). It moves when the world says another state; a step whose session never was is Stopped,
//! which reminds you. A step with no living session that was not moved gets one look by the watch
//! (`Judge::wake_key`); with the 3 looks of 12 hours used it goes to Your call, which is its park. A ticket Jira
//! reopened after its PR merged (`reopen.rs`) waits for Start or its chat: no look.
use prw_core::config::Settings;
use prw_core::door::{self, Moved};
use prw_core::log;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use prw_pr::reread::{Found, Reread as Said};
use prw_sessions::judge::{Judge, KeyLook};

use crate::flow::TABLE;
use crate::reopen::Reopen;
use crate::ticket::Ticket;

/// The check's turn: each step past its limit that reads again is read, once a stay, and moved when the read says so.
pub(crate) struct Reread<'a> {
    pub state_dir: &'a StateDir,
    pub now: i64,
}

impl Reread<'_> {
    pub(crate) fn run(&self, reg: &Registry, conn: &mut Connection) -> Vec<String> {
        let Self { state_dir, now } = *self;
        let settings = Settings::of(state_dir);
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
            .waits(conn);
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
                match ticket.advance((conn, reg), (event, &why), Who::Check, now) {
                    Ok(Moved::Moved { to, .. }) => line.push_str(&format!(", moved to {to}")),
                    Ok(Moved::Same { .. }) => {}
                    Err(why) => line.push_str(&format!(", not moved: {why}")),
                }
            } else if !waiting && ticket.sessions(conn).is_empty() {
                let look = KeyLook {
                    tbl: TABLE,
                    key: &one.key,
                    state: def.word,
                    found: &found.words,
                };
                let (said, again) = Self::look(state_dir, conn, &look, now);
                line.push_str(&said);
                looking = again;
            }
            let keep = if looking {
                Said::keep_looking
            } else {
                Said::keep
            };
            if let Err(why) = keep(conn, TABLE, &one.key, kept.since, &found.words) {
                line.push_str(&format!(", not kept: {}", why.line));
            }
            log::action(&line);
            lines.push(line);
        }
        lines
    }
}

impl Reread<'_> {
    /// The look by the watch at a step the read did not move: one start, or Your call (the park) when the step had its
    /// looks of 12 hours. The words are what the line of the read adds, and whether the step is read again when the
    /// look is over (a look started, or failed to start).
    fn look(
        state_dir: &StateDir,
        conn: &mut Connection,
        look: &KeyLook,
        now: i64,
    ) -> (String, bool) {
        let started = Judge {
            state_dir,
            conn: &mut *conn,
        }
        .wake_key(look, now);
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
