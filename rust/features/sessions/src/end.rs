//! How a session ends: closed by prw (its owner is done, or it sat idle too long), or gone with its host. A place
//! under the cap is given back when its record ends.
use std::path::Path;
use std::time::Duration;

use prw_core::clock;
use prw_core::session::client;
use prw_core::store::Connection;

use crate::record::{self, Record};

/// A session is Starting from its claim until its host answers; this long before a silent host counts as gone.
const START_GRACE: i64 = 30;
/// How long a closed host may take to go.
const CLOSING: Duration = Duration::from_secs(3);

/// Closes the session: its program is killed, its host ends, its record ends. Claude's id stays, to resume it.
pub fn close(conn: &mut Connection, state_dir: &Path, session: &Record) -> Result<(), String> {
    let _ = client::end(state_dir, &session.host);
    wait_gone(state_dir, &session.host, CLOSING);
    record::set_state(conn, &session.id, "ended")
}

/// Waits until no host answers under `id`, `limit` at most.
pub fn wait_gone(state_dir: &Path, id: &str, limit: Duration) {
    let ends = std::time::Instant::now() + limit;
    while client::info(state_dir, id).is_ok() && std::time::Instant::now() < ends {
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Ends the records whose host is gone, and closes the sessions that have lasted past their state's time (Starting
/// that never became Working, Idle for too long).
pub fn reap(conn: &mut Connection, state_dir: &Path) -> Result<(), String> {
    let now = clock::now();
    for session in record::live(conn)? {
        let starting = session.state == "starting" && session.began + START_GRACE > now;
        if !starting && client::info(state_dir, &session.host).is_err() {
            record::set_state(conn, &session.id, "ended")?;
        } else if crate::overdue(&session.state, session.event_at.max(session.began), now) {
            close(conn, state_dir, &session)?;
        }
    }
    Ok(())
}
