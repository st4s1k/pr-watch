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

const START_GRACE: i64 = 30;
const CLOSING: Duration = Duration::from_secs(3);

pub struct End<'a> {
    state_dir: &'a StateDir,
}

impl<'a> End<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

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

    #[allow(clippy::disallowed_methods)]
    pub fn wait_gone(&self, id: &str, limit: Duration) {
        let ends = std::time::Instant::now() + limit;
        while Client::new(self.state_dir).info(id).is_ok() && std::time::Instant::now() < ends {
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    pub fn reap(&self, conn: &mut Connection) -> Result<(), Error> {
        let now = clock::now();
        let settings = Settings::of(self.state_dir);
        for session in Record::live(conn)? {
            let starting = session.state == "starting" && session.began + START_GRACE > now;
            let info = Client::new(self.state_dir).info(&session.host);
            if !starting && info.is_err() {
                if !session.pr.is_empty() {
                    log::action(&format!(
                        "{}: cleared stale session record {}",
                        session.pr, session.id
                    ));
                }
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
