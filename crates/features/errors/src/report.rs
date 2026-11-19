//! What a part reports, and keeping it: one error is kept as a record and announced by the rules. Nothing here raises:
//! a failure to report must not stop what failed.
use std::sync::OnceLock;

use prw_core::clock;
use prw_core::config::Settings;
use prw_core::power::Power;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use rusqlite::params;

use crate::record::{Record, COLUMNS};
use crate::rules::{self, SEVERITIES};
use crate::text::Message;

const DETAIL_MAX: usize = 4000;
const STILL_FAILING_MINUTES: i64 = 30;

static RELEASE: OnceLock<fn() -> String> = OnceLock::new();

/// What a part reports.
pub struct Report {
    pub source: String,
    pub severity: String,
    pub message: String,
    pub detail: Option<String>,
    pub fix_hint: Option<String>,
    pub link: Option<String>,
    pub repo: Option<String>,
    pub pr: Option<i64>,
    /// Who reported it: "prw", "you", "session <id>".
    pub reporter: String,
    /// Only `recovered` says it stopped (a check every hour is not a stop).
    pub recovers: bool,
    /// Kept, not announced.
    pub quiet: bool,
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
        }
    }

    /// Says where the running release comes from (the updates part cannot be a dependency here); the program sets it once.
    pub fn release_from(release: fn() -> String) {
        let _ = RELEASE.set(release);
    }

    /// The session whose environment names it, if this runs in one.
    pub fn session() -> Option<String> {
        std::env::var("PR_WATCH_BACKGROUND")
            .ok()
            .filter(|id| !id.is_empty())
    }

    /// Who runs this: the session whose environment names it, else you.
    pub fn caller() -> String {
        Self::session().map_or_else(|| "you".into(), |id| format!("session {id}"))
    }

    /// A stable short id for a key (FNV-1a, 12 hex digits).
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

    /// How often "still failing" is said, in minutes (0: never).
    fn still_failing_minutes(state_dir: &StateDir) -> i64 {
        Settings::of(state_dir).setting("errors")["still_failing_minutes"]
            .as_i64()
            .map_or(STILL_FAILING_MINUTES, |minutes| minutes.max(0))
    }

    /// Keep one error and announce it by the rules; its record, or None when it could not be kept.
    pub fn send(&self, state_dir: &StateDir) -> Option<(Record, bool)> {
        let mut conn = store::open(&state_dir.db()).ok()?;
        let silent = self.quiet || Power::of(state_dir).is_off();
        let every = Self::still_failing_minutes(state_dir);
        let release = RELEASE.get().map(|release| release());
        let (record, new, said) =
            self.keep(&mut conn, clock::now(), every, silent, release.as_deref())?;
        if said && !record.shared_notice(&conn) {
            record.announce(state_dir);
        }
        Some((record, new))
    }

    /// Keep it: the record, whether this is a new stretch, and whether it is announced now.
    fn keep(
        &self,
        conn: &mut Connection,
        now: i64,
        every: i64,
        silent: bool,
        version: Option<&str>,
    ) -> Option<(Record, bool, bool)> {
        let given = self;
        let severity = if SEVERITIES.contains(&given.severity.as_str()) {
            given.severity.as_str()
        } else {
            "error"
        };
        let message = Message(&Message(&given.message).redacted()).one_line();
        let detail = Some(Message(&given.detail.clone().unwrap_or_default()).redacted())
            .map(|detail| Self::shortened(detail.trim()))
            .filter(|detail| !detail.is_empty());
        let key = Message(&message).key(&given.source, given.repo.as_deref());
        let id = Self::id_of(&key);
        let link = given
            .link
            .as_deref()
            .filter(|link| link.starts_with("http"));
        let tx = store::Store::write(conn).ok()?;
        tx.execute(
            "INSERT INTO error_history (at, error_id, source, severity, repo, message, detail) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![now, id, given.source, severity, given.repo, message, detail],
        )
        .ok()?;
        let found = tx
            .query_row(
                &format!("SELECT {COLUMNS} FROM errors WHERE key = ?1"),
                [&key],
                Record::read,
            )
            .ok();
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
        });
        // A stretch is new when it never was, when it was fixed since the last time, or when it was quiet for an hour.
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
        }
        record.severity = severity.into();
        record.message = message;
        record.detail = detail;
        record.fix_hint = given
            .fix_hint
            .as_deref()
            .map(|hint| Message(&Message(hint).redacted()).one_line());
        record.link = link.map(|link| Message(link).redacted()).or(record.link);
        record.pr = given.pr.or(record.pr);
        record.reporter = given.reporter.clone();
        record.count += 1;
        record.last_seen = now;
        record.version = version.map(String::from).or(record.version);
        record.recovered_at = None;
        let notice = rules::next_notice(&record.facts(), now, every).filter(|_| !silent);
        if let Some(notice) = notice {
            record.notice = Some(notice.into());
            record.notice_at = Some(now);
        }
        record.save(&tx).ok()?;
        tx.commit().ok()?;
        Some((record, new, notice.is_some()))
    }
}
