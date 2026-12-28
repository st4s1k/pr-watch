use std::sync::{Arc, OnceLock};

use prw_core::budget::Over;
use prw_core::config::Settings;
use prw_core::errorreport::{ErrorNote, ErrorReporter, DETAIL_MAX};
use prw_core::log::OrLog;
use prw_core::notifier::Notifier;
use prw_core::redact::Redact;
use prw_store::power::Power;
use prw_store::store::{self, params, Db, SqlResult, Tx};
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::record::{Record, COLUMNS};
use crate::rules::{self, SEVERITIES};
use crate::text::Message;

const STILL_FAILING_MINUTES: i64 = 30;

static RELEASE: OnceLock<fn() -> String> = OnceLock::new();
pub(crate) static NOTIFIER: OnceLock<Arc<dyn Notifier>> = OnceLock::new();

pub struct Report {
    pub source: String,
    pub severity: String,
    pub message: String,
    pub detail: Option<String>,
    pub fix_hint: Option<String>,
    pub link: Option<String>,
    pub repo: Option<String>,
    pub pr: Option<i64>,
    pub reporter: String,
    pub recovers: bool,
    pub quiet: bool,
    pub key: Option<String>,
    pub occurrence: Option<String>,
}

impl Report {
    pub fn new(source: &str, severity: &str, message: &str) -> Report {
        Report {
            source: source.into(),
            severity: severity.into(),
            message: message.into(),
            detail: None,
            fix_hint: None,
            link: None,
            repo: None,
            pr: None,
            reporter: "prw".into(),
            recovers: false,
            quiet: false,
            key: None,
            occurrence: None,
        }
    }

    pub fn release_from(release: fn() -> String) {
        let _ = RELEASE.set(release);
    }

    pub fn slow(over: &Over) -> Report {
        let mut report = Report::new(
            "slow",
            "warning",
            &format!("{} took longer than {}", over.words, over.limit),
        );
        let pane = over
            .pane
            .as_ref()
            .map(|(name, ms)| format!("; of it the {name} pane, {ms:.0} ms"))
            .unwrap_or_default();
        let step = over
            .step
            .as_ref()
            .map(|(name, ms)| format!(" Slowest step: {name}, {ms:.0} ms{pane}."))
            .unwrap_or_default();
        let own = over
            .own_ms
            .map(|ms| format!(", {ms:.0} ms of it the window's own work"))
            .unwrap_or_default();
        report.detail = Some(format!("It took {:.0} ms{own}.{step}", over.ms));
        report.reporter = "PR Watch".into();
        report.quiet = true;
        report
    }

    pub fn over_budget(state_dir: &StateDir, over: &Over) {
        let report = Self::slow(over);
        let state_dir = state_dir.clone();
        std::thread::spawn(move || {
            let _ = report.send(&state_dir);
        });
    }

    pub fn save_failure(what: &str, detail: &str) -> Report {
        let mut report = Report::new("save", "warning", &format!("Could not save {what}"));
        report.detail = Some(detail.to_string());
        report.reporter = "PR Watch".into();
        report.quiet = true;
        report
    }

    pub fn save_failed(state_dir: &StateDir, what: &str, detail: &str) {
        let report = Self::save_failure(what, detail);
        let state_dir = state_dir.clone();
        std::thread::spawn(move || {
            let _ = report.send(&state_dir);
        });
    }

    pub fn notices_through(notifier: Arc<dyn Notifier>) {
        let _ = NOTIFIER.set(notifier);
    }

    pub fn session() -> Option<String> {
        std::env::var("PR_WATCH_BACKGROUND")
            .ok()
            .filter(|id| !id.is_empty())
    }

    pub fn caller() -> String {
        Self::session().map_or_else(|| "you".into(), |id| format!("session {id}"))
    }

    fn id_of(key: &str) -> String {
        let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        format!("{hash:016x}")[..12].to_string()
    }

    fn shortened(detail: &str) -> String {
        let count = detail.chars().count();
        if count > DETAIL_MAX {
            let tail: String = detail.chars().skip(count - DETAIL_MAX).collect();
            format!("…{tail}")
        } else {
            detail.to_string()
        }
    }

    fn kept_text(given: &str) -> Option<String> {
        let kept = Self::shortened(Redact(given).text().trim());
        (!kept.is_empty()).then_some(kept)
    }

    pub fn still_failing_minutes(state_dir: &StateDir) -> i64 {
        Settings::of(state_dir).setting("errors")["still_failing_minutes"]
            .as_i64()
            .map_or(STILL_FAILING_MINUTES, |minutes| minutes.max(0))
    }

    fn open(state_dir: &StateDir) -> Result<Db, prw_store::StoreError> {
        store::open(&state_dir.db())
    }

    pub fn send(&self, state_dir: &StateDir) -> Option<(Record, bool)> {
        let mut conn = Self::open(state_dir).ok()?;
        let silent = self.quiet || Power::of(state_dir).is_off();
        let every = Self::still_failing_minutes(state_dir);
        let release = RELEASE
            .get()
            .map(|&release| prw_core::started::Started::current(release));
        let (record, new, said) =
            self.keep(&mut conn, clock::now(), every, silent, release.as_deref())?;
        if said && !record.shared_notice(&conn) {
            record.announce(state_dir);
        }
        Some((record, new))
    }

    fn from_note(note: ErrorNote) -> Report {
        let mut error = Report::new(&note.source, note.severity.word(), &note.message);
        error.detail = note.detail;
        error.quiet = note.quiet;
        error.key = note.key;
        error.occurrence = note.occurrence;
        if note.use_caller {
            error.reporter = Report::caller();
        }
        error
    }

    fn keep(
        &self,
        conn: &mut Db,
        now: i64,
        every: i64,
        silent: bool,
        version: Option<&str>,
    ) -> Option<(Record, bool, bool)> {
        conn.write(|tx| self.keep_in(tx, now, every, silent, version))
            .ok()
    }

    fn keep_in(
        &self,
        tx: &Tx<'_>,
        now: i64,
        every: i64,
        silent: bool,
        version: Option<&str>,
    ) -> SqlResult<(Record, bool, bool)> {
        let given = self;
        let severity = if SEVERITIES.contains(&given.severity.as_str()) {
            given.severity.as_str()
        } else {
            "error"
        };
        let message = Message(&given.message).kept();
        let detail = given.detail.as_deref().and_then(Self::kept_text);
        let occurrence = given.occurrence.as_deref().and_then(Self::kept_text);
        let key = given
            .key
            .clone()
            .unwrap_or_else(|| Message(&message).key(&given.source, given.repo.as_deref()));
        let id = Self::id_of(&key);
        let link = given
            .link
            .as_deref()
            .filter(|link| link.starts_with("http"));
        tx.exec(
            "INSERT INTO error_history (at, error_id, source, severity, repo, message, detail) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![now, id, given.source, severity, given.repo, message, occurrence.as_ref().or(detail.as_ref())],
        )?;
        let found = tx.query_opt(
            &format!("SELECT {COLUMNS} FROM errors WHERE key = ?1"),
            [&key],
            Record::read,
        )?;
        let mut record = found.clone().unwrap_or_else(|| Record {
            id: id.clone(),
            key: key.clone(),
            source: given.source.clone(),
            severity: severity.into(),
            message: String::new(),
            detail: None,
            fix_hint: None,
            link: None,
            repo: given.repo.clone(),
            pr: given.pr,
            reporter: given.reporter.clone(),
            count: 0,
            first_seen: now,
            last_seen: now,
            recovered_at: None,
            acknowledged_at: None,
            back: false,
            notice: None,
            notice_at: None,
            failing_since: Some(now),
            version: None,
            came_back_at: None,
        });
        let new = found.as_ref().is_none_or(|old| {
            old.recovered_at.is_some_and(|fixed| fixed >= old.last_seen)
                || (!given.recovers && now - old.last_seen > rules::REOPEN_AFTER)
        });
        if new && found.is_some() && !rules::fixing(&record.facts(), now) {
            record.acknowledged_at = None;
            record.notice = None;
            record.notice_at = None;
            record.failing_since = Some(now);
            record.back = true;
            if record.recovered_at.is_some() {
                record.came_back_at = Some(now);
            }
        }
        record.judged(severity);
        record.message = message;
        record.detail = detail;
        record.fix_hint = given.fix_hint.as_deref().map(|hint| Message(hint).kept());
        record.link = link.map(|link| Redact(link).text()).or(record.link);
        record.pr = given.pr.or(record.pr);
        record.reporter.clone_from(&given.reporter);
        record.count += 1;
        record.last_seen = now;
        record.version = version.map(String::from).or(record.version);
        record.recovered_at = None;
        let notice = rules::next_notice(&record.facts(), now, every).filter(|_| !silent);
        if let Some(notice) = notice {
            record.notice = Some(notice.into());
            record.notice_at = Some(now);
        }
        record.save(tx)?;
        Ok((record, new, notice.is_some()))
    }
}

pub struct ErrorLog;

impl ErrorReporter for ErrorLog {
    fn report(&self, state_dir: &StateDir, note: ErrorNote) {
        let _ = Report::from_note(note).send(state_dir);
    }

    fn recovered(&self, state_dir: &StateDir, source: &str) {
        Record::recovered(state_dir, source);
    }

    fn report_rollup(
        &self,
        state_dir: &StateDir,
        serve_key: &str,
        supersede_globs: &[&str],
        update: &mut dyn FnMut(Option<&str>) -> (String, ErrorNote),
    ) {
        let conn = match Report::open(state_dir) {
            Ok(conn) => conn,
            Err(why) => {
                prw_core::log::action(&format!("error rollup open failed: {why}"));
                return;
            }
        };
        let now = clock::now();
        let every = Report::still_failing_minutes(state_dir);
        let release = RELEASE
            .get()
            .map(|&release| prw_core::started::Started::current(release));
        let power_off = Power::of(state_dir).is_off();
        let saved = conn.write(|tx| -> SqlResult<(Record, bool)> {
            let existing: Option<String> = tx.query_opt(
                "SELECT value FROM serve WHERE name = ?1",
                [serve_key],
                |row| row.get(0),
            )?;
            let (encoded, note) = update(existing.as_deref());
            tx.exec(
                "INSERT INTO serve (name, value) VALUES (?1, ?2) ON CONFLICT(name) DO UPDATE SET value = excluded.value",
                params![serve_key, encoded],
            )?;
            let silent = note.quiet || power_off;
            let error = Report::from_note(note);
            let (record, _new, said) =
                error.keep_in(tx, now, every, silent, release.as_deref())?;
            if !supersede_globs.is_empty() {
                Record::infos_superseded_in(tx, now, &record.source, &record.key, supersede_globs)?;
            }
            Ok((record, said))
        });
        match saved {
            Ok((record, said)) => {
                if said && !record.shared_notice(&conn) {
                    record.announce(state_dir);
                }
            }
            Err(_) => {
                saved.or_log("error rollup");
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/report.rs"]
pub(crate) mod tests;
