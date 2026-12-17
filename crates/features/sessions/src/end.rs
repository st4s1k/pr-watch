use crate::Error;
use std::path::Path;
use std::time::Duration;

use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::programs::Programs;
use prw_core::session::start::READY;
use prw_core::session::{env, ClientError, Life};
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::{clock, SessionId};

use crate::images::Images;
use crate::launch::Launcher;
use crate::pulse::Pulse;
use crate::record::Record;
use crate::sender::{Sender, OPENED};
use crate::sessionfolder::SessionFolder;
use crate::trust::Trust;
use crate::worked::Worked;
use crate::Session;

const START_GRACE_MARGIN: i64 = 30;
const UNHEARD: i64 = 60;
const CLOSING: Duration = Duration::from_secs(3);

fn start_grace() -> i64 {
    i64::try_from(READY.as_secs()).unwrap_or(60) + START_GRACE_MARGIN
}
const TRUST_ASKED: &str = "trust-asked";
const TRUST_RESTARTED: &str = "trust-restarted";

pub(crate) trait Host {
    fn info(&self, host: &SessionId) -> Result<serde_json::Value, ClientError>;
    fn screen(&self, host: &SessionId) -> Result<serde_json::Value, ClientError>;
    fn press(&self, host: &SessionId, keys: &[u8]) -> Result<(), ClientError>;
    fn end(&self, host: &SessionId);
    fn wait_gone(&self, host: &SessionId, limit: Duration) -> Life;
    fn trust(&self, folder: &Path);
    fn open(&self, session: &Record) -> Result<(), ClientError>;
    fn restart(&self, id: &SessionId) -> Result<(), Error>;
}

fn log_end_error(result: Result<(), ClientError>) {
    if let Err(why) = result {
        if !matches!(why, ClientError::NotRunning(_)) {
            Err::<(), _>(why).or_log("end session");
        }
    }
}

struct RealHost<'a>(&'a End<'a>);

impl Host for RealHost<'_> {
    fn info(&self, host: &SessionId) -> Result<serde_json::Value, ClientError> {
        self.0.sessions.info(host)
    }

    fn screen(&self, host: &SessionId) -> Result<serde_json::Value, ClientError> {
        self.0.sessions.screen(host)
    }

    fn press(&self, host: &SessionId, keys: &[u8]) -> Result<(), ClientError> {
        self.0.sessions.press(host, keys)
    }

    fn end(&self, host: &SessionId) {
        log_end_error(self.0.sessions.end(host));
    }

    fn wait_gone(&self, host: &SessionId, limit: Duration) -> Life {
        self.0.wait_gone(host, limit)
    }

    fn trust(&self, folder: &Path) {
        let _ = env::trust(folder);
    }

    fn open(&self, session: &Record) -> Result<(), ClientError> {
        Sender::new(self.0.state_dir, self.0.sessions).open(session)
    }

    fn restart(&self, id: &SessionId) -> Result<(), Error> {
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

    pub fn close(&self, conn: &mut Db, session: &Record) -> Result<(), Error> {
        crate::event::Event::clear_asking(conn, &session.id);
        Record::set_state(conn, &session.id, Session::Ended)?;
        self.finish(conn, session);
        Ok(())
    }

    pub fn finish(&self, conn: &mut Db, session: &Record) {
        let _span = tracing::info_span!(target: "spans", "session.end").entered();
        if let Some(ref sid) = session.host {
            log_end_error(self.sessions.end(sid));
            if self.wait_gone(sid, CLOSING) != Life::Gone {
                log::action(&format!("{}: its host did not go", session.id));
            }
        }
        SessionFolder::remove_if_ended(self.state_dir, conn, &session.id);
        Worked::of(self.state_dir).log(conn, self.jira, session, None);
        Images::of(self.state_dir, self.programs).prune();
    }

    pub fn wait_gone(&self, id: &SessionId, limit: Duration) -> Life {
        let began = clock::begin();
        loop {
            let life = self.sessions.life(id);
            if life == Life::Gone || began.elapsed() >= limit {
                return life;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    pub fn reap(&self, conn: &mut Db) -> Result<(), Error> {
        self.reap_with(conn, &RealHost(self))
    }

    fn trust_check(conn: &mut Db, session: &Record, host: &dyn Host) -> bool {
        let Some(ref sid) = session.host else {
            return false;
        };
        let Ok(screen) = host.screen(sid) else {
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
            .note_get(TRUST_ASKED, session.id.as_str())
            .ok()
            .flatten();
        let began = session.began.to_string();
        if asked.as_deref() != Some(began.as_str()) {
            if !session.folder.is_empty() {
                host.trust(Path::new(&session.folder));
            }
            if host.press(sid, &keys).is_ok() {
                keep::Keep::on(conn)
                    .note_put(TRUST_ASKED, session.id.as_str(), &began)
                    .or_log("trust asked note");
                log::action(&format!("{}: answered the trust question", session.id));
                return true;
            }
            return false;
        }
        let restarted = keep::Keep::on(conn)
            .note_get(TRUST_RESTARTED, session.id.as_str())
            .ok()
            .flatten();
        let since = session.since.to_string();
        if restarted.as_deref() != Some(since.as_str()) {
            host.end(sid);
            if host.wait_gone(sid, CLOSING) != Life::Gone {
                return false;
            }
            keep::Keep::on(conn)
                .note_put(TRUST_RESTARTED, session.id.as_str(), &since)
                .or_log("trust restarted note");
            if let Err(why) = Record::set_state(conn, &session.id, Session::Ended) {
                log::action(&format!("{}: trust restart failed: {why}", session.id));
                return true;
            }
            match host.restart(&session.id) {
                Ok(()) => {
                    log::action(&format!(
                        "{}: restarted after the trust question stayed",
                        session.id
                    ));
                }
                Err(why) => {
                    log::action(&format!("{}: trust restart failed: {why}", session.id));
                }
            }
            return true;
        }
        false
    }

    fn up_since(info: &serde_json::Value) -> i64 {
        info["since"]
            .as_str()
            .and_then(clock::parse)
            .unwrap_or_default()
    }

    fn open_again(conn: &Db, session: &Record, host: &dyn Host, up: i64, now: i64) {
        if !session.waits_for_task() {
            return;
        }
        let notes = keep::Keep::on(conn);
        let last = notes
            .note_get(OPENED, session.id.as_str())
            .ok()
            .flatten()
            .and_then(|at| at.parse().ok())
            .unwrap_or_default();
        if now - up.max(session.began).max(last) < UNHEARD {
            return;
        }
        let Some(session) = Record::get(conn, &session.id)
            .ok()
            .flatten()
            .filter(Record::waits_for_task)
        else {
            return;
        };
        notes
            .note_put(OPENED, session.id.as_str(), &now.to_string())
            .or_log("opening line note");
        match host.open(&session) {
            Ok(()) => log::action(&format!(
                "{}: its hooks were not loaded, its opening line is typed again",
                session.id
            )),
            Err(why) => log::action(&format!(
                "{}: its opening line was not typed again: {why}",
                session.id
            )),
        }
    }

    pub(crate) fn reap_with(&self, conn: &mut Db, host: &dyn Host) -> Result<(), Error> {
        let now = clock::now();
        let settings = Settings::of(self.state_dir);
        for session in Record::live(conn)? {
            let starting = session.state == "starting" && session.began + start_grace() > now;
            let info = match session.host {
                Some(ref sid) => host.info(sid),
                None => Err(ClientError::NotRunning(String::new())),
            };
            let life = Life::of(&info);
            if !starting && life == Life::Gone {
                if !session.pr.is_empty() {
                    log::action(&format!(
                        "{}: cleared stale session record {}",
                        session.pr, session.id
                    ));
                }
                Worked::of(self.state_dir).log(conn, self.jira, &session, None);
                Images::of(self.state_dir, self.programs).prune();
                crate::event::Event::clear_asking(conn, &session.id);
                Record::end_as(conn, &session.id, "its window closed")?;
                continue;
            }
            if session.cli == prw_core::cli::Cli::Claude
                && session.state == "starting"
                && life == Life::There
                && Self::trust_check(conn, &session, host)
            {
                continue;
            }
            let up = info.as_ref().ok().map(Self::up_since);
            let attached = info.is_ok_and(|info| info["attached"] == true);
            let overdue = if session.state == "starting" {
                Session::overdue(&session.state, session.began, now, &settings)
            } else {
                session.lasted(conn, attached, &settings, now)
            };
            if overdue && !Pulse::holds(conn, &session, now) {
                let why = format!(
                    "{} too long",
                    Session::state_word(&session.state).to_lowercase()
                );
                log::action(&format!("{}: closed: {why}", session.id));
                crate::event::Event::clear_asking(conn, &session.id);
                Record::end_as(conn, &session.id, &why)?;
                if let Some(ref sid) = session.host {
                    host.end(sid);
                    if host.wait_gone(sid, CLOSING) != Life::Gone {
                        log::action(&format!("{}: its host did not go", session.id));
                    }
                }
                Worked::of(self.state_dir).log(conn, self.jira, &session, None);
                Images::of(self.state_dir, self.programs).prune();
            } else if let Some(up) = up {
                Self::open_again(conn, &session, host, up, now);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/end.rs"]
mod tests;
