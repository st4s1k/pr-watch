use std::sync::Mutex;

use prw_core::errorreport::{ErrorNote, ErrorReporter, ErrorSeverity};
use prw_core::log::OrLog;
use prw_store::store::{self, params, SqlResult};
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::refused::{SINGLE_STEPS, SOURCE};
use crate::weekstats::{Example, Refusal, WeekStats};

const WEEKS: &str = "Steps the guard refused, week of ";
static RECORD_LOCK: Mutex<()> = Mutex::new(());

pub(crate) struct WeekCount<'a> {
    state_dir: &'a StateDir,
}

impl<'a> WeekCount<'a> {
    pub(crate) fn on(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub(crate) fn record(&self, errors: &dyn ErrorReporter, now: i64, refusal: &Refusal) {
        let _guard = RECORD_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let monday = clock::week_monday(now);
        let serve_key = format!("guard-week:{monday}");
        let conn = match store::open(&self.state_dir.db()) {
            Ok(conn) => conn,
            Err(why) => {
                prw_core::log::action(&format!("guard week count open failed: {why}"));
                return;
            }
        };
        let example = Example::of(refusal);
        let saved = conn.write(|tx| -> SqlResult<WeekStats> {
            let existing: Option<String> = tx.query_opt(
                "SELECT value FROM serve WHERE name = ?1",
                [&serve_key],
                |row| row.get(0),
            )?;
            let mut stats: WeekStats = existing
                .as_deref()
                .and_then(|raw| serde_json::from_str(raw).ok())
                .unwrap_or_default();
            stats.count(refusal, example.clone());
            let encoded = serde_json::to_string(&stats).unwrap_or_default();
            tx.exec(
                "INSERT INTO serve (name, value) VALUES (?1, ?2) ON CONFLICT(name) DO UPDATE SET value = excluded.value",
                params![serve_key, encoded],
            )?;
            Ok(stats)
        });
        let Ok(stats) = saved else {
            saved.or_log("guard week count");
            return;
        };
        let key = format!("{SOURCE}|guard-week|{monday}");
        errors.report(
            self.state_dir,
            ErrorNote {
                source: SOURCE.into(),
                severity: ErrorSeverity::Info,
                message: format!("{WEEKS}{monday}"),
                detail: Some(stats.detail()),
                use_caller: false,
                quiet: true,
                key: Some(key.clone()),
                occurrence: Some(example.text()),
            },
        );
        errors.infos_superseded(
            self.state_dir,
            SOURCE,
            &key,
            &[&format!("{WEEKS}*"), SINGLE_STEPS],
        );
    }
}

#[cfg(test)]
#[path = "tests/week.rs"]
mod tests;
