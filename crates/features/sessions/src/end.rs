use crate::Error;
use std::path::Path;
use std::time::Duration;

use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::programs::Programs;
use prw_core::session::start::READY;
use prw_core::session::{env, ClientError, HostEnd, Kind, Life};
use prw_core::sessions::Sessions;
use prw_store::keep;
use prw_store::pass::Pass;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted, SessionId};

use crate::handover::Handover;
use crate::hosted::Hosted;
use crate::images::Images;
use crate::lane::{Direct, Lane};
use crate::launch::Launcher;
use crate::planhold::PlanHold;
use crate::planstop::PlanStop;
use crate::pulse::Pulse;
use crate::record::Record;
use crate::sender::{Sender, OPENED};
use crate::sessionfolder::SessionFolder;
use crate::trust::Trust;
use crate::unreadrow::{HostRead, UnreadRow};
use crate::Session;

const START_GRACE_MARGIN: i64 = 30;
const RESTART_GAP: i64 = 30;
const UNHEARD: i64 = 60;

fn in_start_grace(began: i64, now: i64) -> bool {
    began > now - i64::try_from(READY.as_secs()).unwrap_or(60) - START_GRACE_MARGIN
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
    fn restart(&self, id: &SessionId, input: &str) -> Result<(), Error>;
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
        if let Err(why) = env::trust(folder) {
            log::action(&format!("trust mark not saved: {why}"));
        }
    }

    fn open(&self, session: &Record) -> Result<(), ClientError> {
        Sender::new(self.0.state_dir, self.0.sessions).open(session)
    }

    fn restart(&self, id: &SessionId, input: &str) -> Result<(), Error> {
        Launcher::resume_only(
            self.0.state_dir,
            self.0.sessions,
            self.0.programs,
            id,
            input,
        )
        .map(|_| ())
    }
}

pub struct End<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
}

impl<'a> End<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
        }
    }

    pub fn close(&self, conn: &mut Db, session: &Record) -> Result<(), Error> {
        crate::event::Event::clear_asking(conn, &session.id);
        Record::set_state(conn, &session.id, Session::Ended)?;
        self.finish(conn, &session.hosted());
        Ok(())
    }

    pub fn finish(&self, conn: &mut Db, session: &Hosted) {
        let _span = tracing::info_span!(target: "spans", "session.end").entered();
        self.finish_host(session);
        self.clean_up(conn, &session.id);
    }

    pub fn finish_host(&self, session: &Hosted) {
        Self::stop_host(&RealHost(self), session);
    }

    fn stop_host(host: &dyn Host, session: &Hosted) {
        if Self::end_host(host, session) != Life::Gone {
            tracing::debug!(session = %session.id, "session host did not exit before timeout");
        }
    }

    fn end_host(host: &dyn Host, session: &Hosted) -> Life {
        let Some(ref sid) = session.host else {
            return Life::Gone;
        };
        host.end(sid);
        let life = host.wait_gone(sid, HostEnd::LIMIT);
        if life != Life::Gone {
            log::action(&format!("{}: its host did not go", session.id));
        }
        life
    }

    pub fn clean_up(&self, conn: &Db, id: &SessionId) {
        SessionFolder::remove_if_ended(self.state_dir, conn, id);
        Images::of(self.state_dir, self.programs).prune();
    }

    pub fn mark_ended(conn: &mut Db, id: &SessionId, began: i64) -> Result<bool, Error> {
        let Some(kept) = Record::get(conn, id)? else {
            return Ok(false);
        };
        if kept.began != began || kept.state == "ended" {
            return Ok(false);
        }
        crate::event::Event::clear_asking(conn, id);
        Record::set_state(conn, id, Session::Ended)?;
        Ok(true)
    }

    pub fn close_in(&self, lane: &impl Lane, session: &Record) -> Result<bool, Error> {
        let _span = tracing::info_span!(target: "spans", "session.end").entered();
        self.finish_host(&session.hosted());
        let (id, began) = (session.id.clone(), session.began);
        if !lane.write(move |db| Self::mark_ended(db, &id, began))?? {
            return Ok(false);
        }
        lane.read(|db| SessionFolder::remove_if_ended(self.state_dir, db, &session.id))?;
        Images::of(self.state_dir, self.programs).prune();
        Ok(true)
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
        uncounted::tick();
        self.reap_with(conn, &RealHost(self))
    }

    fn screen_lines(host: &dyn Host, session: &Record) -> Vec<String> {
        let Some(ref sid) = session.host else {
            return Vec::new();
        };
        let Ok(screen) = host.screen(sid) else {
            return Vec::new();
        };
        screen["lines"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|line| line.as_str().map(str::to_string))
            .collect()
    }

    fn trust_check(lane: &impl Lane, session: &Record, host: &dyn Host, lines: &[String]) -> bool {
        let Some(ref sid) = session.host else {
            return false;
        };
        let Some(keys) = Trust::answer_keys(lines) else {
            return false;
        };
        let note_of = |name: &'static str| {
            let id = session.id.to_string();
            lane.read(|db| keep::Keep::on(db).note_get(name, &id).ok().flatten())
                .ok()
                .flatten()
        };
        let put = |name: &'static str, value: String, what: &'static str| {
            let id = session.id.to_string();
            lane.write(move |db| {
                keep::Keep::on(db).note_put(name, &id, &value).or_log(what);
            })
            .or_log(what);
        };
        let asked = note_of(TRUST_ASKED);
        let began = session.began.to_string();
        if asked.as_deref() != Some(began.as_str()) {
            if !session.folder.is_empty() {
                host.trust(Path::new(&session.folder));
            }
            if host.press(sid, &keys).is_ok() {
                put(TRUST_ASKED, began, "trust asked note");
                log::action(&format!("{}: answered the trust question", session.id));
                return true;
            }
            return false;
        }
        let restarted = note_of(TRUST_RESTARTED);
        let since = session.since.to_string();
        if restarted.as_deref() != Some(since.as_str()) {
            if Self::end_host(host, &session.hosted()) != Life::Gone {
                return false;
            }
            put(TRUST_RESTARTED, since, "trust restarted note");
            let id = session.id.clone();
            let ended = lane
                .write(move |db| Record::set_state(db, &id, Session::Ended))
                .and_then(|done| done);
            if let Err(why) = ended {
                log::action(&format!("{}: trust restart failed: {why}", session.id));
                return true;
            }
            match host.restart(&session.id, "") {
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

    fn open_again(lane: &impl Lane, session: &Record, host: &dyn Host, up: i64, now: i64) {
        if !session.waits_for_task() {
            return;
        }
        let last = lane
            .read(|db| {
                keep::Keep::on(db)
                    .note_get(OPENED, session.id.as_str())
                    .ok()
                    .flatten()
                    .and_then(|at| at.parse().ok())
            })
            .ok()
            .flatten()
            .unwrap_or_default();
        if now - up.max(session.began).max(last) < UNHEARD {
            return;
        }
        let Some(session) = lane
            .read(|db| {
                Record::get(db, &session.id)
                    .ok()
                    .flatten()
                    .filter(Record::waits_for_task)
            })
            .ok()
            .flatten()
        else {
            return;
        };
        let id = session.id.to_string();
        lane.write(move |db| {
            keep::Keep::on(db)
                .note_put(OPENED, &id, &now.to_string())
                .or_log("opening line note");
        })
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
        self.reap_through(&Direct::on(conn), host)
    }

    pub fn reap_in(&self, lane: &impl Lane) -> Result<(), Error> {
        uncounted::tick();
        self.reap_through(lane, &RealHost(self))
    }

    fn reap_through(&self, lane: &impl Lane, host: &dyn Host) -> Result<(), Error> {
        let now = clock::now();
        let settings = Settings::of(self.state_dir);
        let (live, unread) = UnreadRow::apart(lane.read(Record::live_rows)??);
        for row in unread {
            if Self::unread_is_over(&row, host, now) {
                self.end_unread(lane, row)?;
            } else {
                row.log_once();
            }
        }
        let mut slot_taken = live
            .iter()
            .any(|one| one.restarted && one.began + RESTART_GAP > now);
        for session in live {
            let starting = session.state == "starting" && in_start_grace(session.began, now);
            let info = match session.host {
                Some(ref sid) => host.info(sid),
                None => Err(ClientError::NotRunning(String::new())),
            };
            let life = Life::of(&info);
            if !starting && life == Life::Gone {
                if let Err(why) = self.reap_gone(lane, host, &session, &mut slot_taken) {
                    log::action(&format!("{}: skipped gone session: {why}", session.id));
                }
                continue;
            }
            if session.cli.provider().checks_screen_refusal()
                && matches!(session.state.as_str(), "starting" | "working")
                && life == Life::There
            {
                let lines = Self::screen_lines(host, &session);
                if session.state == "starting" && Self::trust_check(lane, &session, host, &lines) {
                    continue;
                }
                if let Some(refusal) = PlanStop::reaps_refusal(session.kind)
                    .then(|| {
                        PlanStop::refusal_on_screen(&session, &lines)
                            .or_else(|| PlanStop::refusal_in_log(&session))
                    })
                    .flatten()
                {
                    if self.handle_refusal(lane, host, &session, &settings, &refusal, now)? {
                        continue;
                    }
                }
            }
            let up = info.as_ref().ok().map(Self::up_since);
            let attached = info.is_ok_and(|info| info["attached"] == true);
            let overdue = if session.state == "starting" {
                Session::overdue(&session.state, session.began, now, &settings)
            } else {
                lane.read(|db| session.lasted(db, attached, &settings, now))?
            };
            if overdue && !lane.read(|db| Pulse::holds(db, self.state_dir, &session, now))? {
                let why = format!(
                    "{} too long",
                    Session::state_word(&session.state).to_lowercase()
                );
                log::action(&format!("{}: closed: {why}", session.id));
                if !Self::end_if_same(lane, &session, &why)? {
                    continue;
                }
                Self::stop_host(host, &session.hosted());
                Images::of(self.state_dir, self.programs).prune();
            } else if let Some(up) = up {
                Self::open_again(lane, &session, host, up, now);
            }
        }
        Ok(())
    }

    fn unread_is_over(row: &UnreadRow, host: &dyn Host, now: i64) -> bool {
        let starting = row.may_be_starting
            && row
                .run
                .began
                .is_some_and(|began| in_start_grace(began, now));
        !starting
            && match row.run.host {
                HostRead::NoHost => true,
                HostRead::Named(ref sid) => Life::of(&host.info(sid)) == Life::Gone,
                HostRead::Unreadable => false,
            }
    }

    fn end_unread(&self, lane: &impl Lane, row: UnreadRow) -> Result<(), Error> {
        let closed = format!("{row}; its program is gone, so it is closed");
        let ended = lane.write(move |db| {
            let ended = row.end(db)?;
            if let (true, Ok(id)) = (ended, row.id.parse()) {
                crate::event::Event::clear_asking(db, &id);
            }
            Ok::<_, Error>(ended)
        })??;
        if ended {
            log::action(&closed);
            Images::of(self.state_dir, self.programs).prune();
        }
        Ok(())
    }

    fn reap_gone(
        &self,
        lane: &impl Lane,
        host: &dyn Host,
        session: &Record,
        slot_taken: &mut bool,
    ) -> Result<(), Error> {
        let (done, pass_closed) = lane.read(|db| {
            let done = session.done_since(db)?;
            let closed = session.kind == Kind::Review
                && !session.pr.is_empty()
                && Pass::kept(db, &session.pr)?.is_some_and(|pass| pass != Pass::Running);
            Ok::<_, Error>((done, closed))
        })??;
        if done || pass_closed || session.restarted || session.kind == Kind::Mine {
            if !session.pr.is_empty() {
                log::action(&format!(
                    "{}: cleared stale session record {}",
                    session.pr, session.id
                ));
            }
            Images::of(self.state_dir, self.programs).prune();
            Self::end_if_same(lane, session, "its window closed")?;
            return Ok(());
        }
        if *slot_taken {
            return Ok(());
        }
        *slot_taken = true;
        if !Self::mark_for_restart(lane, session)? {
            return Ok(());
        }
        let words = if session.kind == Kind::Chat {
            ""
        } else {
            session.go_on_words()
        };
        if let Err(why) = host.restart(&session.id, words) {
            if !matches!(why, Error::RunsAlready(_)) {
                let id = session.id.clone();
                if let Err(give_back) = lane
                    .write(move |db| Record::set_restarted(db, &id, false))
                    .and_then(|inner| inner)
                {
                    log::action(&format!(
                        "{}: giving back restart retry failed: {give_back}",
                        session.id
                    ));
                }
            }
            log::action(&format!("{}: starting it again failed: {why}", session.id));
        }
        Ok(())
    }

    fn mark_for_restart(lane: &impl Lane, session: &Record) -> Result<bool, Error> {
        let seen = session.clone();
        lane.write(move |db| {
            if !seen.is_still(db) {
                return Ok(false);
            }
            crate::event::Event::clear_asking(db, &seen.id);
            Record::set_restarted(db, &seen.id, true)?;
            Record::end_as(db, &seen.id, "its window closed")?;
            Ok(true)
        })?
    }

    fn end_if_same(lane: &impl Lane, session: &Record, why: &str) -> Result<bool, Error> {
        let (seen, why) = (session.clone(), why.to_string());
        lane.write(move |db| {
            if !seen.is_still(db) {
                return Ok(false);
            }
            crate::event::Event::clear_asking(db, &seen.id);
            Record::end_as(db, &seen.id, &why)?;
            Ok(true)
        })?
    }

    fn handle_refusal(
        &self,
        lane: &impl Lane,
        host: &dyn Host,
        session: &Record,
        settings: &Settings,
        refusal: &str,
        now: i64,
    ) -> Result<bool, Error> {
        let state_dir = self.state_dir.clone();
        let cli = session.cli;
        let refusal_s = refusal.to_string();
        lane.write(move |db| {
            PlanHold::record_refusal(db, &state_dir, cli, &refusal_s, now)
                .or_log("provider refusal note");
        })
        .or_log("provider refusal note");
        let ended_why = format!("{} cannot use its subscription: {refusal}", cli.name());
        log::action(&format!("{}: closed: {ended_why}", session.id));
        if !Self::end_if_same(lane, session, &ended_why)? {
            return Ok(false);
        }
        Self::stop_host(host, &session.hosted());
        Images::of(self.state_dir, self.programs).prune();
        if !matches!(session.kind, Kind::Mine | Kind::Watch)
            && session.continued_from.is_none()
            && Cli::usage_fallback(settings)
        {
            let can = lane
                .read(|db| Handover::can_continue_read(db, self.state_dir, session, now))
                .ok()
                .flatten();
            if can.is_some() {
                if let Err(why) = host.restart(&session.id, session.go_on_words()) {
                    log::action(&format!(
                        "{}: failover after refusal failed: {why}",
                        session.id
                    ));
                }
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
#[path = "tests/end.rs"]
mod tests;
