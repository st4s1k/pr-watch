//! How a session ends: closed by prw (its owner is done, or it sat idle too long), or gone with its host.
use crate::Error;
use std::time::Duration;

use prw_core::config::Settings;
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, log};

use crate::images::Images;
use crate::pulse::Pulse;
use crate::record::Record;
use crate::worked::Worked;
use crate::Session;

/// A session is Starting from its claim until its first hook word; this long before a silent host counts as gone.
const START_GRACE: i64 = 30;
/// How long a closed host may take to go.
const CLOSING: Duration = Duration::from_secs(3);

/// How sessions end, under one state folder.
pub struct End<'a> {
    state_dir: &'a StateDir,
}

impl<'a> End<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    /// Closes the session: its record ends, its program is killed, its host ends. Claude's id stays, to resume it. The
    /// record ends first: the killed program's end word (`Event::ended`) then meets a closed session and starts nothing.
    pub fn close(&self, conn: &mut Connection, session: &Record) -> Result<(), Error> {
        Record::set_state(conn, &session.id, Session::Ended)?;
        self.finish(conn, session);
        Ok(())
    }

    pub fn finish(&self, conn: &mut Connection, session: &Record) {
        let _ = Client::new(self.state_dir).end(&session.host);
        self.wait_gone(&session.host, CLOSING);
        Worked::of(self.state_dir).log(conn, session, None);
        Images::of(self.state_dir).prune();
    }

    /// Waits until no host answers under `id`, `limit` at most.
    #[allow(clippy::disallowed_methods)] // stray until app-root
    pub fn wait_gone(&self, id: &str, limit: Duration) {
        let ends = std::time::Instant::now() + limit;
        while Client::new(self.state_dir).info(id).is_ok() && std::time::Instant::now() < ends {
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    /// Ends the records whose host is gone, and closes the sessions that have lasted past their state's time (Starting
    /// that never became Working, Idle for too long).
    pub fn reap(&self, conn: &mut Connection) -> Result<(), Error> {
        let now = clock::now();
        let settings = Settings::of(self.state_dir);
        for session in Record::live(conn)? {
            let starting = session.state == "starting" && session.began + START_GRACE > now;
            let info = Client::new(self.state_dir).info(&session.host);
            if !starting && info.is_err() {
                Worked::of(self.state_dir).log(conn, &session, None);
                Images::of(self.state_dir).prune();
                Record::set_state(conn, &session.id, Session::Ended)?;
                continue;
            }
            let attached = info.is_ok_and(|info| info["attached"] == true);
            let overdue = if session.state == "starting" {
                Session::overdue(&session.state, session.began, now, &settings)
            } else {
                session.lasted(conn, attached, &settings, now)
            };
            // an idle session with work open and no result is the watch's to look at first (`Pulse::holds`)
            if overdue && !Pulse::holds(conn, &session, now) {
                log::action(&format!(
                    "{}: closed: {} too long",
                    session.id,
                    Session::state_word(&session.state).to_lowercase()
                ));
                self.close(conn, &session)?;
            }
        }
        Ok(())
    }
}
