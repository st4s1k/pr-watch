//! One error as it is kept in pr-watch.db's `errors` table: counted, announced by the rules, acknowledged, and shown
//! as the page and the words say it. Nothing here raises: a failure to report must not stop what failed.
use prw_core::config::Settings;
use prw_core::power::Power;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use prw_core::{clock, notify};
use rusqlite::{params, Row};
use serde_json::{json, Value};

use crate::rules::{self, Facts, SEVERITIES};
use crate::Error;

pub(crate) const COLUMNS: &str =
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
    pub(crate) fn read(row: &Row) -> rusqlite::Result<Record> {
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

    pub(crate) fn facts(&self) -> Facts<'_> {
        Facts {
            severity: &self.severity,
            notice: self.notice.as_deref(),
            notice_at: self.notice_at,
            recovered_at: self.recovered_at,
            acknowledged: self.acknowledged(),
        }
    }

    /// The open errors of `source` work again (the part saw its step run fine).
    pub fn recovered(state_dir: &StateDir, source: &str) {
        let Ok(mut conn) = store::open(&state_dir.db()) else {
            return;
        };
        let Ok(tx) = store::Store::write(&mut conn) else {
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
        let Ok(tx) = store::Store::write(&mut conn) else {
            return;
        };
        let mut told = Vec::new();
        let all = Self::list_in(&tx, true).unwrap_or_default();
        for mut record in all {
            if matches!(record.notice.as_deref(), Some("failing" | "still"))
                && record.recovered_at.is_some()
                && !rules::fixing(&record.facts(), now)
            {
                record.notice = Some("recovered".into());
                record.notice_at = Some(now);
                if record.save(&tx).is_ok() {
                    told.push(record);
                }
            }
        }
        if tx.commit().is_ok() && !Power::of(state_dir).is_off() {
            for record in &told {
                record.announce(state_dir);
            }
        }
    }
    /// Acknowledge these ids (None: every open one); how many.
    pub fn acknowledge(
        conn: &mut Connection,
        ids: Option<&[String]>,
        now: i64,
    ) -> rusqlite::Result<usize> {
        let tx = store::Store::write(conn)?;
        let mut done = 0;
        for record in Self::list_in(&tx, true)? {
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
    pub fn list(conn: &Connection, all: bool) -> Result<Vec<Record>, Error> {
        Ok(Self::list_in(conn, all)?)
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
    pub(crate) fn save(&self, tx: &rusqlite::Transaction) -> rusqlite::Result<()> {
        let record = self;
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
    pub(crate) fn announce(&self, state_dir: &StateDir) {
        let record = self;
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
    /// True when another error with the same cause, severity and announcement was announced just before: gh logged out
    /// fails every repo's steps at once, and one notification says it. The record keeps its announcement (the page's toast).
    pub(crate) fn shared_notice(&self, conn: &Connection) -> bool {
        let record = self;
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
    /// One record as plain text: Copy details on the page.
    pub fn text(&self) -> String {
        let record = self;
        let times = if record.count == 1 {
            "once".to_string()
        } else {
            format!("{} times", record.count)
        };
        let mut lines = vec![
            format!(
                "[{}] {}: {}",
                record.severity, record.source, record.message
            ),
            format!(
                "{times}, first seen {}, last seen {}{}{}",
                clock::stamp(record.first_seen),
                clock::stamp(record.last_seen),
                record.recovered_at.map_or(String::new(), |at| format!(
                    ", recovered {}",
                    clock::stamp(at)
                )),
                record.acknowledged_at.map_or(String::new(), |at| format!(
                    ", acknowledged {}",
                    clock::stamp(at)
                )),
            ),
            format!("Reported by {}", record.reporter),
        ];
        if let Some(hint) = &record.fix_hint {
            lines.push(format!("Fix: {hint}"));
        }
        if let Some(link) = &record.link {
            lines.push(format!("Link: {link}"));
        }
        if let Some(detail) = &record.detail {
            lines.push(format!("Detail:\n{detail}"));
        }
        lines.join("\n")
    }
    /// How often and when, as a row says it: "once · 14:41", or "3 times · first Fri 08:30 · last 14:41", then when it
    /// works again and when it was acknowledged: every time as `now` sees it.
    pub fn times(&self, now: i64) -> String {
        let record = self;
        let mut line = if record.count == 1 {
            format!("once · {}", clock::when(record.last_seen, now))
        } else {
            format!(
                "{} times · first {} · last {}",
                record.count,
                clock::when(record.first_seen, now),
                clock::when(record.last_seen, now)
            )
        };
        if let Some(back) = record.recovered_at {
            line.push_str(&format!(" · works again since {}", clock::when(back, now)));
        }
        if let Some(at) = record.acknowledged_at {
            line.push_str(&format!(" · acknowledged {}", clock::when(at, now)));
        }
        line
    }
    /// One record as the page reads it (camelCase, stamps as text), with whether it is resolved and its times line, so
    /// the new window draws them and works out neither.
    pub fn json(&self) -> Value {
        let record = self;
        json!({
            "resolved": record.resolved(), "times": record.times(clock::now()),
            "id": record.id, "source": record.source, "severity": record.severity, "message": record.message,
            "detail": record.detail, "fixHint": record.fix_hint, "link": record.link, "repo": record.repo,
            "pr": record.pr, "reporter": record.reporter, "count": record.count,
            "firstSeen": clock::stamp(record.first_seen), "lastSeen": clock::stamp(record.last_seen),
            "recoveredAt": stamp(record.recovered_at), "acknowledged": record.acknowledged(),
            "acknowledgedAt": stamp(record.acknowledged_at), "back": record.back, "notice": record.notice,
            "noticeAt": stamp(record.notice_at), "failingSince": stamp(record.failing_since), "version": record.version, "text": record.text(),
        })
    }
    /// The announcements made after `since`, oldest first: the page's toasts (`notices`), in the notification's words.
    pub fn notices(records: &[Self], since: i64) -> Vec<Value> {
        let mut found: Vec<&Self> = records
            .iter()
            .filter(|record| {
                record.notice.is_some() && record.notice_at.is_some_and(|at| at > since)
            })
            .collect();
        found.sort_by_key(|record| record.notice_at);
        found
            .into_iter()
            .map(|record| {
                let (text, _) = record.notice_words();
                json!({"id": record.id, "notice": record.notice, "at": stamp(record.notice_at), "severity": record.severity, "text": text})
            })
            .collect()
    }
}

fn stamp(at: Option<i64>) -> Value {
    at.map_or(Value::Null, |at| json!(clock::stamp(at)))
}

#[cfg(test)]
#[path = "tests/record.rs"]
mod tests;
