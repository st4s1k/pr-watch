//! How a session ends: closed by prw (its owner is done, or it sat idle too long), or gone with its host.
use std::time::Duration;

use prw_core::pass::Pass;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, log};

use crate::images::Images;
use crate::record::{self, Record};
use crate::worked;
use crate::Session;

/// A session is Starting from its claim until its host answers; this long before a silent host counts as gone.
const START_GRACE: i64 = 30;
/// How long a closed host may take to go.
const CLOSING: Duration = Duration::from_secs(3);

/// Closes the session: its record ends, its program is killed, its host ends. Claude's id stays, to resume it. The
/// record ends first: the killed program's end word (`event::ended`) then meets a closed session and starts nothing.
pub fn close(conn: &mut Connection, state_dir: &StateDir, session: &Record) -> Result<(), String> {
    record::set_state(conn, &session.id, Session::Ended)?;
    let _ = state_dir.end_session(&session.host);
    wait_gone(state_dir, &session.host, CLOSING);
    worked::log(conn, state_dir, session, None);
    Images::of(state_dir).prune();
    Ok(())
}

/// Waits until no host answers under `id`, `limit` at most.
#[allow(clippy::disallowed_methods)] // stray until app-root
pub fn wait_gone(state_dir: &StateDir, id: &str, limit: Duration) {
    let ends = std::time::Instant::now() + limit;
    while state_dir.session_info(id).is_ok() && std::time::Instant::now() < ends {
        std::thread::sleep(Duration::from_millis(25));
    }
}

impl Record {
    /// True when the session has lasted past its time at `now`. A review session stays open `stay_open_minutes` after
    /// its pass instead of the Idle table's time, and not while its terminal is open (`attached`) or its pass is
    /// paused: that one waits for Resume, however long.
    fn lasted(&self, conn: &Connection, attached: bool, state_dir: &StateDir, now: i64) -> bool {
        let since = self.event_at.max(self.began);
        if self.kind != Kind::Review {
            return crate::overdue(&self.state, since, now);
        }
        self.state == "idle"
            && !attached
            && now > since + state_dir.settings().stay_open_minutes() * 60
            && !matches!(Pass::kept(conn, &self.pr), Ok(Some(Pass::Paused)))
    }
}

/// Ends the records whose host is gone, and closes the sessions that have lasted past their state's time (Starting
/// that never became Working, Idle for too long).
pub fn reap(conn: &mut Connection, state_dir: &StateDir) -> Result<(), String> {
    let now = clock::now();
    for session in record::live(conn)? {
        let starting = session.state == "starting" && session.began + START_GRACE > now;
        let info = state_dir.session_info(&session.host);
        if !starting && info.is_err() {
            worked::log(conn, state_dir, &session, None);
            Images::of(state_dir).prune();
            record::set_state(conn, &session.id, Session::Ended)?;
            continue;
        }
        let attached = info.is_ok_and(|info| info["attached"] == true);
        let overdue = if session.state == "starting" {
            crate::overdue(&session.state, session.began, now)
        } else {
            session.lasted(conn, attached, state_dir, now)
        };
        if overdue {
            log::action(&format!("{}: closed: idle too long", session.id));
            close(conn, state_dir, &session)?;
        }
    }
    Ok(())
}
