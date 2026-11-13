//! The records of pr-watch.db's `errors` table: one per distinct error (its key), counted, announced by the rules, and
//! every occurrence a row of `error_history` (the Logs sheet's Errors tab). Nothing here raises: a failure to report
//! must not stop what failed.
use prw_core::config::Settings;
use std::sync::OnceLock;

use prw_core::power::Power;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use prw_core::{clock, notify};
use rusqlite::{params, Row};

use crate::rules::{self, Facts, SEVERITIES};
use crate::text;

const DETAIL_MAX: usize = 4000;
const COLUMNS: &str =
    "id, key, source, severity, message, detail, fix_hint, link, repo, pr, reporter, count, \
    first_seen, last_seen, recovered_at, acknowledged_at, back, notice, notice_at, failing_since, version";

/// One error as it is kept.
#[derive(Clone, Debug)]
pub struct Record {
    pub id: String,
    pub key: String,
    pub source: String,
    pub severity: String,
    pub message: String,
    pub detail: Option<String>,
    pub fix_hint: Option<String>,
    pub link: Option<String>,
    pub repo: Option<String>,
    pub pr: Option<i64>,
    pub reporter: String,
    pub count: i64,
    pub first_seen: i64,
    pub last_seen: i64,
    pub recovered_at: Option<i64>,
    pub acknowledged_at: Option<i64>,
    /// It came again after it stopped.
    pub back: bool,
    pub notice: Option<String>,
    pub notice_at: Option<i64>,
    pub failing_since: Option<i64>,
    /// The release that last had it (None: kept before records carried it).
    pub version: Option<String>,
}

impl Record {
    fn read(row: &Row) -> rusqlite::Result<Record> {
        Ok(Record {
            id: row.get(0)?,
            key: row.get(1)?,
            source: row.get(2)?,
            severity: row.get(3)?,
            message: row.get(4)?,
            detail: row.get(5)?,
            fix_hint: row.get(6)?,
            link: row.get(7)?,
            repo: row.get(8)?,
            pr: row.get(9)?,
            reporter: row.get(10)?,
            count: row.get(11)?,
            first_seen: row.get(12)?,
            last_seen: row.get(13)?,
            recovered_at: row.get(14)?,
            acknowledged_at: row.get(15)?,
            back: row.get::<_, i64>(16)? != 0,
            notice: row.get(17)?,
            notice_at: row.get(18)?,
            failing_since: row.get(19)?,
            version: row.get(20)?,
        })
    }

    pub fn acknowledged(&self) -> bool {
        self.acknowledged_at.is_some()
    }

    /// Needs nothing from you: acknowledged, or working again.
    pub fn resolved(&self) -> bool {
        self.acknowledged() || self.recovered_at.is_some()
    }

    /// The words of its announcement (the notification and the page's toast): the text and the subtitle.
    pub fn notice_words(&self) -> (String, String) {
        rules::notice_text(
            self.notice.as_deref().unwrap_or("failing"),
            &self.severity,
            &self.source,
            &self.message,
            self.failing_since.unwrap_or(self.first_seen),
        )
    }

    fn facts(&self) -> Facts<'_> {
        Facts {
            severity: &self.severity,
            notice: self.notice.as_deref(),
            notice_at: self.notice_at,
            recovered_at: self.recovered_at,
            acknowledged: self.acknowledged(),
        }
    }
}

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
}

static RELEASE: OnceLock<fn() -> String> = OnceLock::new();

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
    session().map_or_else(|| "you".into(), |id| format!("session {id}"))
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

/// Keep one error and announce it by the rules; its record, or None when it could not be kept.
pub fn report(state_dir: &StateDir, given: &Report) -> Option<(Record, bool)> {
    let mut conn = store::open(&state_dir.db()).ok()?;
    let silent = given.quiet || Power::of(state_dir).is_off();
    let every = rules::still_failing_minutes(state_dir);
    let release = RELEASE.get().map(|release| release());
    let (record, new, said) = keep(
        &mut conn,
        given,
        clock::now(),
        every,
        silent,
        release.as_deref(),
    )?;
    if said && !shared_notice(&conn, &record) {
        announce(state_dir, &record);
    }
    Some((record, new))
}

/// Keep it: the record, whether this is a new stretch, and whether it is announced now.
fn keep(
    conn: &mut Connection,
    given: &Report,
    now: i64,
    every: i64,
    silent: bool,
    version: Option<&str>,
) -> Option<(Record, bool, bool)> {
    let severity = if SEVERITIES.contains(&given.severity.as_str()) {
        given.severity.as_str()
    } else {
        "error"
    };
    let message = text::one_line(&text::redact(&given.message));
    let detail = Some(text::redact(&given.detail.clone().unwrap_or_default()))
        .map(|detail| shortened(detail.trim()))
        .filter(|detail| !detail.is_empty());
    let key = text::key(&given.source, &message, given.repo.as_deref());
    let id = id_of(&key);
    let link = given
        .link
        .as_deref()
        .filter(|link| link.starts_with("http"));
    let tx = store::write(conn).ok()?;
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
        .map(|hint| text::one_line(&text::redact(hint)));
    record.link = link.map(text::redact).or(record.link);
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
    save(&tx, &record).ok()?;
    tx.commit().ok()?;
    Some((record, new, notice.is_some()))
}

fn save(tx: &rusqlite::Transaction, record: &Record) -> rusqlite::Result<()> {
    tx.execute(
        &format!(
            "INSERT OR REPLACE INTO errors ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)"
        ),
        params![
            record.id, record.key, record.source, record.severity, record.message, record.detail, record.fix_hint,
            record.link, record.repo, record.pr, record.reporter, record.count, record.first_seen, record.last_seen,
            record.recovered_at, record.acknowledged_at, record.back, record.notice, record.notice_at,
            record.failing_since, record.version,
        ],
    )
    .map(|_| ())
}

/// One notification for a record's announcement. Outside the working hours, or with the Notifications switch off, only
/// a critical one is sent.
fn announce(state_dir: &StateDir, record: &Record) {
    let settings = Settings::of(state_dir);
    let working = settings.notifications_on() && settings.working_at(clock::now());
    if !working && record.severity != "critical" {
        return;
    }
    let (message, _) = record.notice_words();
    let title = settings.setting("title");
    let title = title
        .as_str()
        .filter(|title| !title.is_empty())
        .unwrap_or("PR Watch");
    let card = match (&record.repo, record.pr) {
        (Some(repo), Some(pr)) => format!("{repo}/{pr}"),
        _ => String::new(),
    };
    notify::send(title, &message, &card);
}

/// The open errors of `source` work again (the part saw its step run fine).
pub fn recovered(state_dir: &StateDir, source: &str) {
    let Ok(mut conn) = store::open(&state_dir.db()) else {
        return;
    };
    let Ok(tx) = store::write(&mut conn) else {
        return;
    };
    let marked = tx.execute(
        "UPDATE errors SET recovered_at = ?1 WHERE source = ?2 AND recovered_at IS NULL",
        params![clock::now(), source],
    );
    if marked.is_ok() {
        let _ = tx.commit();
    }
}

/// Says "works again" for each announced error that stayed fixed; called after each check.
pub fn announce_recovered(state_dir: &StateDir) {
    let Ok(mut conn) = store::open(&state_dir.db()) else {
        return;
    };
    let now = clock::now();
    let Ok(tx) = store::write(&mut conn) else {
        return;
    };
    let mut told = Vec::new();
    let all = list_in(&tx, true).unwrap_or_default();
    for mut record in all {
        if matches!(record.notice.as_deref(), Some("failing" | "still"))
            && record.recovered_at.is_some()
            && !rules::fixing(&record.facts(), now)
        {
            record.notice = Some("recovered".into());
            record.notice_at = Some(now);
            if save(&tx, &record).is_ok() {
                told.push(record);
            }
        }
    }
    if tx.commit().is_ok() && !Power::of(state_dir).is_off() {
        for record in &told {
            announce(state_dir, record);
        }
    }
}

/// Acknowledge these ids (None: every open one); how many.
pub fn acknowledge(
    conn: &mut Connection,
    ids: Option<&[String]>,
    now: i64,
) -> rusqlite::Result<usize> {
    let tx = store::write(conn)?;
    let mut done = 0;
    for record in list_in(&tx, true)? {
        if !record.acknowledged() && ids.is_none_or(|ids| ids.contains(&record.id)) {
            done += tx.execute(
                "UPDATE errors SET acknowledged_at = ?1, back = 0 WHERE id = ?2",
                params![now, record.id],
            )?;
        }
    }
    tx.commit()?;
    Ok(done)
}

fn list_in(conn: &Connection, all: bool) -> rusqlite::Result<Vec<Record>> {
    let mut statement = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM errors ORDER BY last_seen DESC, rowid DESC"
    ))?;
    let rows = statement
        .query_map([], Record::read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter(|record| all || !record.resolved())
        .collect())
}

/// The records, newest first; without `all` only the open ones.
pub fn list(conn: &Connection, all: bool) -> Result<Vec<Record>, String> {
    list_in(conn, all).map_err(|why| format!("pr-watch.db: {why}"))
}

/// How many are open and the worst severity among them: the Errors badge.
pub fn summary(records: &[Record]) -> (usize, Option<&'static str>) {
    let ranks: Vec<usize> = records
        .iter()
        .filter(|record| !record.resolved())
        .map(|record| {
            SEVERITIES
                .iter()
                .position(|s| *s == record.severity)
                .unwrap_or(2)
        })
        .collect();
    (
        ranks.len(),
        ranks.iter().max().map(|rank| SEVERITIES[*rank]),
    )
}

/// One occurrence, as the Logs sheet's Errors tab shows it.
pub struct Occurrence {
    pub n: i64,
    pub at: i64,
    pub id: String,
    pub source: String,
    pub severity: String,
    pub repo: Option<String>,
    pub message: String,
    pub detail: Option<String>,
}

/// The occurrences after row `after` (oldest first), at most `limit`.
pub fn history(conn: &Connection, after: i64, limit: usize) -> Result<Vec<Occurrence>, String> {
    let broken = |why: rusqlite::Error| format!("pr-watch.db: {why}");
    let mut statement = conn
        .prepare("SELECT id, at, error_id, source, severity, repo, message, detail FROM error_history WHERE id > ?1 ORDER BY id LIMIT ?2")
        .map_err(broken)?;
    let rows = statement
        .query_map(params![after, limit as i64], |row| {
            Ok(Occurrence {
                n: row.get(0)?,
                at: row.get(1)?,
                id: row.get(2)?,
                source: row.get(3)?,
                severity: row.get(4)?,
                repo: row.get(5)?,
                message: row.get(6)?,
                detail: row.get(7)?,
            })
        })
        .map_err(broken)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(broken)
}

/// The daily step: the occurrences past `days` go.
pub fn forget_old(state_dir: &StateDir, days: u32) {
    if let Ok(conn) = store::open(&state_dir.db()) {
        let _ = conn.execute(
            "DELETE FROM error_history WHERE at < ?1",
            [clock::now() - i64::from(days) * clock::DAY],
        );
    }
}

// One notification for errors with one cause: gh logged out fails every repo's steps at once, and one notification says it.
/// True when another error with the same cause, severity and announcement was announced just before: gh logged out
/// fails every repo's steps at once, and one notification says it. The record keeps its announcement (the page's toast).
fn shared_notice(conn: &Connection, record: &Record) -> bool {
    let Some(at) = record.notice_at else {
        return false;
    };
    let cause = rules::cause(&record.message);
    let Ok(mut found) = conn.prepare(
        "SELECT message FROM errors WHERE id != ?1 AND severity = ?2 AND notice = ?3 \
         AND notice_at BETWEEN ?4 AND ?5",
    ) else {
        return false;
    };
    found
        .query_map(
            params![
                record.id,
                record.severity,
                record.notice,
                at - rules::SAME_CAUSE,
                at + rules::SAME_CAUSE
            ],
            |row| row.get::<_, String>(0),
        )
        .is_ok_and(|rows| {
            rows.flatten()
                .any(|message| rules::cause(&message) == cause)
        })
}
