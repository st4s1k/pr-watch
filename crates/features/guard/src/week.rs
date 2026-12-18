use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Mutex;

use prw_core::errorreport::{ErrorNote, ErrorReporter, ErrorSeverity};
use prw_core::log::OrLog;
use prw_store::store::{self, params, SqlResult};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde::{Deserialize, Serialize};

use crate::error::Reason;

const SOURCE: &str = "background sessions";
static RECORD_LOCK: Mutex<()> = Mutex::new(());

#[derive(Default, Deserialize, Serialize)]
struct WeekStats {
    total: u64,
    #[serde(default)]
    reasons: BTreeMap<String, u64>,
    #[serde(default)]
    missing: BTreeMap<String, u64>,
}

pub(crate) struct WeekCount<'a> {
    state_dir: &'a StateDir,
}

impl<'a> WeekCount<'a> {
    pub(crate) fn on(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub(crate) fn record(
        &self,
        errors: &dyn ErrorReporter,
        now: i64,
        reason: Reason,
        missing: Option<&str>,
    ) {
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
            stats.total += 1;
            *stats
                .reasons
                .entry(reason.word().to_string())
                .or_insert(0) += 1;
            if let Some(item) = missing {
                *stats.missing.entry(item.to_string()).or_insert(0) += 1;
            }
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
        errors.report(
            self.state_dir,
            ErrorNote {
                source: SOURCE.into(),
                severity: ErrorSeverity::Info,
                message: format!("Steps the guard refused, week of {monday}"),
                detail: Some(Self::format_detail(&stats)),
                fix_hint: None,
                use_caller: false,
                quiet: true,
                key: Some(format!("{SOURCE}|guard-week|{monday}")),
            },
        );
    }

    fn format_detail(stats: &WeekStats) -> String {
        let mut out = format!("Total: {}.", stats.total);
        if !stats.reasons.is_empty() {
            let reasons: Vec<String> = stats
                .reasons
                .iter()
                .map(|(name, count)| format!("{name} {count}"))
                .collect();
            let _ = write!(out, " Reasons: {}.", reasons.join(", "));
        }
        if !stats.missing.is_empty() {
            let mut missing: Vec<(&str, u64)> = stats
                .missing
                .iter()
                .map(|(name, count)| (name.as_str(), *count))
                .collect();
            missing.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
            let items: Vec<String> = missing
                .into_iter()
                .map(|(name, count)| format!("{name} {count}"))
                .collect();
            let _ = write!(out, " Missing: {}.", items.join(", "));
        }
        out
    }
}
