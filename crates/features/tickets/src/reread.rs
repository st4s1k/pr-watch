//! A ticket's step past its limit is read again from the world, once a stay: its plan and build sessions, and Jira
//! (`flow::follow` read Jira's moves earlier in the same check, so a step still here is yours and not done;
//! `Ticket::reread` decides). It moves when the world says another state; a step whose session never was is Stopped,
//! which reminds you. Nothing parks.
use prw_core::config::Settings;
use prw_core::door::{self, Moved};
use prw_core::log;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::{Registry, Who};
use prw_pr::reread::Reread as Said;

use crate::flow::TABLE;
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
        for one in door::list(conn, reg, Some(TABLE)).unwrap_or_default() {
            let due = Said::due(
                conn,
                reg,
                TABLE,
                &one.key,
                settings.auto_fix(),
                &settings,
                now,
            );
            let Ok(Some((kept, _))) = due else {
                continue;
            };
            let ticket = Ticket::of(conn, &one.key);
            let found = ticket.reread(conn);
            let mut line = format!("{}: read again at its limit: {}", one.key, found.words);
            if let Some(event) = found.to {
                let why = format!("read again at its limit: {}", found.words);
                match ticket.advance((conn, reg), (event, &why), Who::Check, now) {
                    Ok(Moved::Moved { to, .. }) => line.push_str(&format!(", moved to {to}")),
                    Ok(Moved::Same { .. }) => {}
                    Err(why) => line.push_str(&format!(", not moved: {why}")),
                }
            }
            if let Err(why) = Said::keep(conn, TABLE, &one.key, kept.since, &found.words) {
                line.push_str(&format!(", not kept: {}", why.line));
            }
            log::action(&line);
            lines.push(line);
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/reread.rs"]
mod tests;
