use prw_answers::errors::ErrorRow;
use prw_core::config::Settings;
use prw_core::log::OrLog;
use prw_core::notify::Notice;
use prw_store::power::Power;
use prw_store::store::{self, params, AsRx, Db, Params, Row, SqlResult, Tx};
use prw_types::clock;
use prw_types::loads::{Load, Loads};
use prw_types::statedir::StateDir;
use serde_json::Value;
use std::collections::HashSet;
use std::fmt::Write as _;

use crate::report::NOTIFIER;
use crate::rules::{self, Facts, SEVERITIES};
use crate::text::Message;
use crate::Error;

pub(crate) const COLUMNS: &str =
    "id, key, source, severity, message, detail, fix_hint, link, repo, pr, reporter, count, \
    first_seen, last_seen, recovered_at, acknowledged_at, back, notice, notice_at, failing_since, version, came_back_at";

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
    pub back: bool,
    pub notice: Option<String>,
    pub notice_at: Option<i64>,
    pub failing_since: Option<i64>,
    pub version: Option<String>,
    pub came_back_at: Option<i64>,
}

impl Record {
    pub(crate) fn read(row: &Row) -> SqlResult<Record> {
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
            came_back_at: row.get(21)?,
        })
    }

    pub fn began(&self) -> i64 {
        self.came_back_at.unwrap_or(self.first_seen)
    }

    pub fn acknowledged(&self) -> bool {
        self.acknowledged_at.is_some()
    }

    pub fn resolved(&self) -> bool {
        self.acknowledged() || self.recovered_at.is_some()
    }

    pub fn notice_words(&self) -> (String, String) {
        rules::notice_text(
            self.notice.as_deref().unwrap_or("failing"),
            &self.severity,
            &self.source,
            &self.message,
            self.failing_since.unwrap_or(self.first_seen),
        )
    }

    pub(crate) fn judged(&mut self, severity: &str) {
        if rules::becomes_critical(&self.severity, severity) && !self.acknowledged() {
            self.notice = None;
            self.notice_at = None;
        }
        self.severity = severity.into();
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

    pub fn recovered(state_dir: &StateDir, source: &str) {
        Self::recovered_where(state_dir, source, 0, "");
    }

    pub fn recovered_repo(state_dir: &StateDir, source: &str, repo: &str) {
        Self::recovered_where(state_dir, source, 1, repo);
    }

    pub fn recovered_unnamed(state_dir: &StateDir, source: &str) {
        Self::recovered_where(state_dir, source, 2, "");
    }

    fn recovered_where(state_dir: &StateDir, source: &str, mode: i64, repo: &str) {
        Self::close(
            state_dir,
            "source = ?2 AND (?3 = 0 OR (?3 = 1 AND repo = ?4) OR (?3 = 2 AND repo IS NULL))",
            params![clock::now(), source, mode, repo],
        );
    }

    pub fn superseded(state_dir: &StateDir, source: &str, message: Option<&str>) {
        let kept = message.map(|message| Message(message).key(source, None));
        Self::close(
            state_dir,
            "(source = ?2 OR instr(source, ?2 || ':') = 1) AND key IS NOT ?3",
            params![clock::now(), source, kept],
        );
    }

    pub(crate) fn infos_superseded_in(
        tx: &Tx<'_>,
        now: i64,
        source: &str,
        kept_key: &str,
        message_globs: &[&str],
    ) -> SqlResult<()> {
        for glob in message_globs {
            tx.exec(
                "UPDATE errors SET recovered_at = ?1 WHERE recovered_at IS NULL \
                 AND source = ?2 AND severity = 'info' AND key != ?3 AND message GLOB ?4 \
                 AND acknowledged_at IS NULL",
                params![now, source, kept_key, glob],
            )?;
        }
        Ok(())
    }

    fn close(state_dir: &StateDir, which: &str, now_first: impl Params + Copy) {
        let Ok(conn) = store::open(&state_dir.db()) else {
            return;
        };
        let open = format!("recovered_at IS NULL AND {which}");
        let none_open = conn
            .rx()
            .query_opt(
                &format!("SELECT ?1 FROM errors WHERE {open} LIMIT 1"),
                now_first,
                |_| Ok(()),
            )
            .is_ok_and(|found| found.is_none());
        if !none_open {
            conn.write(|tx| {
                tx.exec(
                    &format!("UPDATE errors SET recovered_at = ?1 WHERE {open}"),
                    now_first,
                )
            })
            .or_log("recover errors");
        }
    }

    pub fn announce_recovered(state_dir: &StateDir) {
        let Ok(conn) = store::open(&state_dir.db()) else {
            return;
        };
        let now = clock::now();
        let Ok(told) = conn.write(|tx| {
            let mut told = Vec::new();
            let all = Self::list_in(tx, true).unwrap_or_default();
            for mut record in all {
                if matches!(record.notice.as_deref(), Some("failing" | "still"))
                    && record.recovered_at.is_some()
                    && !rules::fixing(&record.facts(), now)
                {
                    record.notice = Some("recovered".into());
                    record.notice_at = Some(now);
                    if record.save(tx).is_ok() {
                        told.push(record);
                    }
                }
            }
            Ok::<_, prw_store::store::SqlError>(told)
        }) else {
            return;
        };
        if !Power::of(state_dir).is_off() {
            let mut causes = HashSet::new();
            for record in &told {
                if causes.insert((record.severity.as_str(), record.cause())) {
                    record.announce(state_dir);
                }
            }
        }
    }
    pub fn acknowledge(conn: &mut Db, ids: Option<&[String]>, now: i64) -> SqlResult<usize> {
        conn.write(|tx| {
            let mut done = 0;
            for record in Self::list_in(tx, true)? {
                if !record.acknowledged() && ids.is_none_or(|ids| ids.contains(&record.id)) {
                    done += tx.exec(
                        "UPDATE errors SET acknowledged_at = ?1, back = 0 WHERE id = ?2",
                        params![now, record.id],
                    )?;
                }
            }
            Ok(done)
        })
    }
    fn list_in(conn: &impl AsRx, all: bool) -> SqlResult<Vec<Record>> {
        let rows = conn.as_rx().query_map(
            &format!("SELECT {COLUMNS} FROM errors ORDER BY last_seen DESC, rowid DESC"),
            [],
            Record::read,
        )?;
        Ok(rows
            .into_iter()
            .filter(|record| all || !record.resolved())
            .collect())
    }
    pub fn list(conn: &impl AsRx, all: bool) -> Result<Vec<Record>, Error> {
        Loads::note(Load::Errors);
        Ok(Self::list_in(conn, all)?)
    }
    pub fn summary(records: &[Record]) -> (usize, Option<&'static str>) {
        let ranks: Vec<usize> = records
            .iter()
            .filter(|record| !record.resolved() && record.severity != "info")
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
    pub(crate) fn save(&self, tx: &Tx<'_>) -> SqlResult<()> {
        let record = self;
        tx.exec(
            &format!(
                "INSERT OR REPLACE INTO errors ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)"
            ),
            params![
                record.id, record.key, record.source, record.severity, record.message, record.detail, record.fix_hint,
                record.link, record.repo, record.pr, record.reporter, record.count, record.first_seen, record.last_seen,
                record.recovered_at, record.acknowledged_at, record.back, record.notice, record.notice_at,
                record.failing_since, record.version, record.came_back_at,
            ],
        )
        .map(|_| ())
    }
    pub(crate) fn announce(&self, state_dir: &StateDir) {
        let Some(notifier) = NOTIFIER.get() else {
            return;
        };
        let record = self;
        if record.severity != "critical" && !Settings::of(state_dir).tells_at(clock::now()) {
            return;
        }
        let (message, _) = record.notice_words();
        let card = match (&record.repo, record.pr) {
            (Some(repo), Some(pr)) => format!("{repo}/{pr}"),
            _ => String::new(),
        };
        notifier.send(
            "PR Watch",
            &Notice {
                message,
                card,
                ..Default::default()
            },
        );
    }
    fn cause(&self) -> String {
        rules::cause_in(self.repo.as_deref(), &self.message)
    }

    pub(crate) fn shared_notice(&self, conn: &impl AsRx) -> bool {
        let record = self;
        let Some(at) = record.notice_at else {
            return false;
        };
        let cause = record.cause();
        conn.as_rx()
            .query_map(
                "SELECT repo, message FROM errors WHERE id != ?1 AND severity = ?2 AND notice = ?3 \
                 AND notice_at BETWEEN ?4 AND ?5",
                params![
                    record.id,
                    record.severity,
                    record.notice,
                    at - rules::SAME_CAUSE,
                    at + rules::SAME_CAUSE
                ],
                |row| {
                    Ok(rules::cause_in(
                        row.get::<_, Option<String>>(0)?.as_deref(),
                        &row.get::<_, String>(1)?,
                    ))
                },
            )
            .is_ok_and(|causes| causes.contains(&cause))
    }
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
            let _ = write!(line, " · works again since {}", clock::when(back, now));
        }
        if let Some(at) = record.acknowledged_at {
            let _ = write!(line, " · acknowledged {}", clock::when(at, now));
        }
        line
    }
    pub fn row(&self, now: i64) -> ErrorRow {
        let record = self;
        ErrorRow {
            resolved: record.resolved(),
            times: record.times(now),
            id: record.id.clone(),
            source: record.source.clone(),
            severity: record.severity.clone(),
            message: record.message.clone(),
            detail: record.detail.clone(),
            fix_hint: record.fix_hint.clone(),
            link: record.link.clone(),
            repo: record.repo.clone(),
            pr: record.pr,
            reporter: record.reporter.clone(),
            count: record.count,
            first_seen: clock::stamp(record.first_seen),
            last_seen: clock::stamp(record.last_seen),
            recovered_at: record.recovered_at.map(clock::stamp),
            acknowledged: record.acknowledged(),
            acknowledged_at: record.acknowledged_at.map(clock::stamp),
            back: record.back,
            notice: record.notice.clone(),
            notice_at: record.notice_at.map(clock::stamp),
            failing_since: record.failing_since.map(clock::stamp),
            version: record.version.clone(),
            text: record.text(),
        }
    }

    pub fn json(&self) -> Value {
        serde_json::to_value(self.row(clock::now())).unwrap_or(Value::Null)
    }
    pub fn notices_typed(records: &[Self], since: i64) -> Vec<prw_answers::slices::ErrorNotice> {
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
                prw_answers::slices::ErrorNotice {
                    id: record.id.clone(),
                    notice: record.notice.clone(),
                    at: record.notice_at.map(clock::stamp),
                    severity: record.severity.clone(),
                    text,
                }
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/record.rs"]
mod tests;
