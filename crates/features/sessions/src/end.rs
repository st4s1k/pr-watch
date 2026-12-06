use crate::Error;
use std::path::Path;
use std::time::Duration;

use prw_core::config::Settings;
use prw_core::programs::Programs;
use prw_core::session::env;
use prw_core::session::ClientError;
use prw_core::sessions::Sessions;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::ticketboard::TicketBoard;
use prw_core::{clock, keep, log};

use crate::images::Images;
use crate::launch::Launcher;
use crate::pulse::Pulse;
use crate::record::Record;
use crate::sessionfolder::SessionFolder;
use crate::trust::Trust;
use crate::worked::Worked;
use crate::Session;

const START_GRACE: i64 = 30;
const CLOSING: Duration = Duration::from_secs(3);
const TRUST_ASKED: &str = "trust-asked";
const TRUST_RESTARTED: &str = "trust-restarted";

pub(crate) trait Host {
    fn info(&self, host: &str) -> Result<serde_json::Value, ClientError>;
    fn screen(&self, host: &str) -> Result<serde_json::Value, ClientError>;
    fn press(&self, host: &str, keys: &[u8]) -> Result<(), ClientError>;
    fn end(&self, host: &str);
    fn wait_gone(&self, host: &str, limit: Duration);
    fn trust(&self, folder: &Path);
    fn restart(&self, id: &str) -> Result<(), Error>;
}

struct RealHost<'a>(&'a End<'a>);

impl Host for RealHost<'_> {
    fn info(&self, host: &str) -> Result<serde_json::Value, ClientError> {
        let id = host
            .parse::<prw_core::SessionId>()
            .map_err(|_| ClientError::NotRunning(host.to_string()))?;
        self.0.sessions.info(&id)
    }

    fn screen(&self, host: &str) -> Result<serde_json::Value, ClientError> {
        let id = host
            .parse::<prw_core::SessionId>()
            .map_err(|_| ClientError::NotRunning(host.to_string()))?;
        self.0.sessions.screen(&id)
    }

    fn press(&self, host: &str, keys: &[u8]) -> Result<(), ClientError> {
        let id = host
            .parse::<prw_core::SessionId>()
            .map_err(|_| ClientError::NotRunning(host.to_string()))?;
        self.0.sessions.press(&id, keys)
    }

    fn end(&self, host: &str) {
        if let Ok(id) = host.parse::<prw_core::SessionId>() {
            let _ = self.0.sessions.end(&id);
        }
    }

    fn wait_gone(&self, host: &str, limit: Duration) {
        self.0.wait_gone(host, limit);
    }

    fn trust(&self, folder: &Path) {
        let _ = env::trust(folder);
    }

    fn restart(&self, id: &str) -> Result<(), Error> {
        Launcher::resume_only(
            self.0.state_dir,
            self.0.sessions,
            self.0.programs,
            self.0.jira,
            id,
            "",
        )
    }
}

pub struct End<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    jira: Option<&'a dyn TicketBoard>,
}

impl<'a> End<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        jira: Option<&'a dyn TicketBoard>,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            jira,
        }
    }

    pub fn close(&self, conn: &mut Connection, session: &Record) -> Result<(), Error> {
        crate::event::Event::clear_asking(conn, &session.id);
        Record::set_state(conn, &session.id, Session::Ended)?;
        self.finish(conn, session);
        Ok(())
    }

    pub fn finish(&self, conn: &mut Connection, session: &Record) {
        if let Ok(id) = session.host.parse::<prw_core::SessionId>() {
            let _ = self.sessions.end(&id);
        }
        self.wait_gone(&session.host, CLOSING);
        Worked::of(self.state_dir).log(conn, self.jira, session, None);
        SessionFolder::remove(self.state_dir, &session.id);
        Images::of(self.state_dir, self.programs).prune();
    }

    pub fn wait_gone(&self, id: &str, limit: Duration) {
        let Ok(id) = id.parse::<prw_core::SessionId>() else {
            return;
        };
        let began = clock::begin();
        while self.sessions.info(&id).is_ok() && began.elapsed() < limit {
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    pub fn reap(&self, conn: &mut Connection) -> Result<(), Error> {
        self.reap_with(conn, &RealHost(self))
    }

    fn trust_check(conn: &mut Connection, session: &Record, host: &dyn Host) -> bool {
        let Ok(screen) = host.screen(&session.host) else {
            return false;
        };
        let lines: Vec<String> = screen["lines"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|line| line.as_str().map(str::to_string))
            .collect();
        let Some(keys) = Trust::answer_keys(&lines) else {
            return false;
        };
        let asked = keep::Keep::on(conn)
            .note_get(TRUST_ASKED, &session.id)
            .ok()
            .flatten();
        let began = session.began.to_string();
        if asked.as_deref() != Some(began.as_str()) {
            if !session.folder.is_empty() {
                host.trust(Path::new(&session.folder));
            }
            if host.press(&session.host, &keys).is_ok() {
                let _ = keep::Keep::on(conn).note_put(TRUST_ASKED, &session.id, &began);
                log::action(&format!("{}: answered the trust question", session.id));
                return true;
            }
            return false;
        }
        let restarted = keep::Keep::on(conn)
            .note_get(TRUST_RESTARTED, &session.id)
            .ok()
            .flatten();
        let since = session.since.to_string();
        if restarted.as_deref() != Some(since.as_str()) {
            let _ = keep::Keep::on(conn).note_put(TRUST_RESTARTED, &session.id, &since);
            host.end(&session.host);
            host.wait_gone(&session.host, CLOSING);
            match host.restart(&session.id) {
                Ok(()) => {
                    log::action(&format!(
                        "{}: restarted after the trust question stayed",
                        session.id
                    ));
                    return true;
                }
                Err(why) => {
                    log::action(&format!("{}: trust restart failed: {why}", session.id));
                }
            }
        }
        false
    }

    pub(crate) fn reap_with(&self, conn: &mut Connection, host: &dyn Host) -> Result<(), Error> {
        let now = clock::now();
        let settings = Settings::of(self.state_dir);
        for session in Record::live(conn)? {
            let starting = session.state == "starting" && session.began + START_GRACE > now;
            let info = host.info(&session.host);
            if !starting && info.is_err() {
                if !session.pr.is_empty() {
                    log::action(&format!(
                        "{}: cleared stale session record {}",
                        session.pr, session.id
                    ));
                }
                Worked::of(self.state_dir).log(conn, self.jira, &session, None);
                Images::of(self.state_dir, self.programs).prune();
                crate::event::Event::clear_asking(conn, &session.id);
                Record::set_state(conn, &session.id, Session::Ended)?;
                continue;
            }
            if session.cli == prw_core::cli::Cli::Claude
                && session.state == "starting"
                && info.is_ok()
                && Self::trust_check(conn, &session, host)
            {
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
                crate::event::Event::clear_asking(conn, &session.id);
                Record::set_state(conn, &session.id, Session::Ended)?;
                host.end(&session.host);
                host.wait_gone(&session.host, CLOSING);
                Worked::of(self.state_dir).log(conn, self.jira, &session, None);
                Images::of(self.state_dir, self.programs).prune();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/end.rs"]
mod tests;
